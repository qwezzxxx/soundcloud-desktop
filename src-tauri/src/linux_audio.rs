use serde::Serialize;

#[derive(Serialize, Clone, Debug)]
pub struct LinuxAudioState {
    pub position: f64,
    pub duration: f64,
    pub paused: bool,
    pub ended: bool,
    pub error: Option<String>,
    pub spectrum: Vec<f32>,
}

#[cfg(target_os = "linux")]
pub(crate) use imp::playing_source;

#[cfg(target_os = "linux")]
mod imp {
    use super::LinuxAudioState;
    use std::collections::VecDeque;
    use std::ffi::{CStr, CString};
    use std::os::raw::{c_char, c_double, c_int, c_uint, c_void};
    use std::ptr;
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};

const RTLD_LAZY: c_int = 1;
const RTLD_GLOBAL: c_int = 0x100;

const GST_STATE_NULL: c_int = 1;
const GST_STATE_READY: c_int = 2;
const GST_STATE_PAUSED: c_int = 3;
const GST_STATE_PLAYING: c_int = 4;

const GST_FORMAT_TIME: c_int = 3;
const GST_SEEK_FLAG_FLUSH: c_int = 1;
const GST_SEEK_FLAG_ACCURATE: c_int = 2;
const GST_SEEK_FLAG_KEY_UNIT: c_int = 4;

const GST_MESSAGE_EOS: c_uint = 1;
const GST_MESSAGE_ERROR: c_uint = 2;
const GST_MESSAGE_ELEMENT: c_uint = 32_768;

const GST_PLAY_FLAG_AUDIO: c_uint = 0x0002;
const GST_PLAY_FLAG_SOFT_VOLUME: c_uint = 0x0010;
const GST_PLAY_FLAG_DOWNLOAD: c_uint = 0x0080;

// Band configuration matching Web Audio EQ in ui/index.html:
// 60Hz (lowshelf @ 80Hz), 250Hz (peak), 1kHz (peak), 4kHz (peak), 12kHz (highshelf @ 10kHz)
const EQ_BAND_CONFIGS: [(c_int, f64, f64); 5] = [
    (1, 80.0, 80.0),       // LOW_SHELF
    (0, 250.0, 250.0),     // PEAK
    (0, 1000.0, 1000.0),   // PEAK
    (0, 4000.0, 4000.0),   // PEAK
    (2, 10000.0, 10000.0), // HIGH_SHELF
];

extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

#[repr(C)]
struct GError {
    domain: u32,
    code: c_int,
    message: *const c_char,
}

struct GstApi {
    gst_init: unsafe extern "C" fn(*mut c_int, *mut *mut *mut c_char),
    gst_element_factory_make: unsafe extern "C" fn(*const c_char, *const c_char) -> *mut c_void,
    gst_parse_bin_from_description:
        unsafe extern "C" fn(*const c_char, c_int, *mut *mut c_void) -> *mut c_void,
    gst_bin_get_by_name: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void,
    gst_child_proxy_get_child_by_index: unsafe extern "C" fn(*mut c_void, c_uint) -> *mut c_void,
    gst_element_set_state: unsafe extern "C" fn(*mut c_void, c_int) -> c_int,
    gst_element_query_position: unsafe extern "C" fn(*mut c_void, c_int, *mut i64) -> c_int,
    gst_element_query_duration: unsafe extern "C" fn(*mut c_void, c_int, *mut i64) -> c_int,
    gst_element_seek_simple: unsafe extern "C" fn(*mut c_void, c_int, c_int, i64) -> c_int,
    gst_element_get_bus: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
    gst_bus_pop_filtered: unsafe extern "C" fn(*mut c_void, c_uint) -> *mut c_void,
    gst_message_get_structure: unsafe extern "C" fn(*mut c_void) -> *const c_void,
    gst_message_parse_error:
        unsafe extern "C" fn(*mut c_void, *mut *mut GError, *mut *mut c_char),
    gst_structure_has_name: unsafe extern "C" fn(*const c_void, *const c_char) -> c_int,
    gst_structure_get_value: unsafe extern "C" fn(*const c_void, *const c_char) -> *const c_void,
    gst_structure_get_uint64: unsafe extern "C" fn(*const c_void, *const c_char, *mut u64) -> c_int,
    gst_value_list_get_size: unsafe extern "C" fn(*const c_void) -> c_uint,
    gst_value_list_get_value: unsafe extern "C" fn(*const c_void, c_uint) -> *const c_void,
    gst_mini_object_unref: unsafe extern "C" fn(*mut c_void),
    gst_object_unref: unsafe extern "C" fn(*mut c_void),
    g_object_set: unsafe extern "C" fn(*mut c_void, *const c_char, ...),
    g_value_get_boxed: unsafe extern "C" fn(*const c_void) -> *const GValueArray,
    g_value_array_get_nth: unsafe extern "C" fn(*const GValueArray, c_uint) -> *const c_void,
    g_value_get_double: unsafe extern "C" fn(*const c_void) -> c_double,
    g_value_get_float: unsafe extern "C" fn(*const c_void) -> f32,
    g_error_free: unsafe extern "C" fn(*mut c_void),
    g_free: unsafe extern "C" fn(*mut c_void),
}

unsafe impl Send for GstApi {}
unsafe impl Sync for GstApi {}

unsafe fn load_sym<T>(handle: *mut c_void, name: &[u8]) -> Result<T, String> {
    let ptr = dlsym(handle, name.as_ptr() as *const c_char);
    if ptr.is_null() {
        let sym = CStr::from_bytes_with_nul_unchecked(name).to_string_lossy();
        return Err(format!("Missing symbol: {sym}"));
    }
    Ok(std::mem::transmute_copy(&ptr))
}

fn gst_api() -> Result<&'static GstApi, String> {
    static API: OnceLock<Result<GstApi, String>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        let gst_lib = dlopen(c"libgstreamer-1.0.so.0".as_ptr(), RTLD_LAZY | RTLD_GLOBAL);
        if gst_lib.is_null() {
            return Err("libgstreamer-1.0.so.0 unavailable".to_string());
        }
        let gobj_lib = dlopen(c"libgobject-2.0.so.0".as_ptr(), RTLD_LAZY | RTLD_GLOBAL);
        if gobj_lib.is_null() {
            return Err("libgobject-2.0.so.0 unavailable".to_string());
        }
        let glib_lib = dlopen(c"libglib-2.0.so.0".as_ptr(), RTLD_LAZY | RTLD_GLOBAL);
        if glib_lib.is_null() {
            return Err("libglib-2.0.so.0 unavailable".to_string());
        }

        let api = GstApi {
            gst_init: load_sym(gst_lib, b"gst_init\0")?,
            gst_element_factory_make: load_sym(gst_lib, b"gst_element_factory_make\0")?,
            gst_parse_bin_from_description: load_sym(gst_lib, b"gst_parse_bin_from_description\0")?,
            gst_bin_get_by_name: load_sym(gst_lib, b"gst_bin_get_by_name\0")?,
            gst_child_proxy_get_child_by_index: load_sym(gst_lib, b"gst_child_proxy_get_child_by_index\0")?,
            gst_element_set_state: load_sym(gst_lib, b"gst_element_set_state\0")?,
            gst_element_query_position: load_sym(gst_lib, b"gst_element_query_position\0")?,
            gst_element_query_duration: load_sym(gst_lib, b"gst_element_query_duration\0")?,
            gst_element_seek_simple: load_sym(gst_lib, b"gst_element_seek_simple\0")?,
            gst_element_get_bus: load_sym(gst_lib, b"gst_element_get_bus\0")?,
            gst_bus_pop_filtered: load_sym(gst_lib, b"gst_bus_pop_filtered\0")?,
            gst_message_get_structure: load_sym(gst_lib, b"gst_message_get_structure\0")?,
            gst_message_parse_error: load_sym(gst_lib, b"gst_message_parse_error\0")?,
            gst_structure_has_name: load_sym(gst_lib, b"gst_structure_has_name\0")?,
            gst_structure_get_value: load_sym(gst_lib, b"gst_structure_get_value\0")?,
            gst_structure_get_uint64: load_sym(gst_lib, b"gst_structure_get_uint64\0")?,
            gst_value_list_get_size: load_sym(gst_lib, b"gst_value_list_get_size\0")?,
            gst_value_list_get_value: load_sym(gst_lib, b"gst_value_list_get_value\0")?,
            gst_mini_object_unref: load_sym(gst_lib, b"gst_mini_object_unref\0")?,
            gst_object_unref: load_sym(gst_lib, b"gst_object_unref\0")?,
            g_object_set: load_sym(gobj_lib, b"g_object_set\0")?,
            g_value_get_boxed: load_sym(gobj_lib, b"g_value_get_boxed\0")?,
            g_value_array_get_nth: load_sym(gobj_lib, b"g_value_array_get_nth\0")?,
            g_value_get_double: load_sym(gobj_lib, b"g_value_get_double\0")?,
            g_value_get_float: load_sym(gobj_lib, b"g_value_get_float\0")?,
            g_error_free: load_sym(glib_lib, b"g_error_free\0")?,
            g_free: load_sym(glib_lib, b"g_free\0")?,
        };
        (api.gst_init)(ptr::null_mut(), ptr::null_mut());
        Ok(api)
    })
    .as_ref()
    .map_err(Clone::clone)
}

// The level element posts one RMS value per channel in a boxed GValueArray.
#[repr(C)]
struct GValueArray {
    n_values: c_uint,
    values: *mut c_void,
    n_prealloced: c_uint,
}

#[derive(Default)]
struct Normalizer {
    enabled: bool,
    gain_db: f64,
}

impl Normalizer {
    // One update per 20 ms RMS window. Link both channels and never boost quiet
    // passages. Limit gain steps so switching modes cannot jump by several dB.
    fn update(&mut self, rms_db: f64) -> f64 {
        let target = if self.enabled {
            ((-16.0 - rms_db) * 0.65).clamp(-10.0, 0.0)
        } else {
            0.0
        };
        let delta = target - self.gain_db;
        let rate = if !self.enabled || delta < 0.0 { 0.10 } else { 0.012 };
        self.gain_db += (delta * rate).clamp(-0.15, 0.15);
        if self.gain_db.abs() < 0.001 {
            self.gain_db = 0.0;
        }
        10.0_f64.powf(self.gain_db / 20.0)
    }
}

struct GstSlot {
    playbin: *mut c_void,
    eq: *mut c_void,
    gain: *mut c_void,
    norm: Normalizer,
    bus: *mut c_void,
    src: String,
    paused: bool,
    ended: bool,
    error: Option<String>,
    volume: f64,
    muted: bool,
    position_s: f64,
    duration_s: f64,
    pending_seek: Option<(f64, Instant)>,
    deferred_seek: Option<(f64, Instant)>,
    spectrum: [f32; 24],
    spec_queue: VecDeque<(f64, [f32; 24])>,
    has_spectrum: bool,
}

unsafe impl Send for GstSlot {}

impl Drop for GstSlot {
    fn drop(&mut self) {
        if let Ok(api) = gst_api() {
            unsafe {
                (api.gst_element_set_state)(self.playbin, GST_STATE_NULL);
                if !self.bus.is_null() {
                    (api.gst_object_unref)(self.bus);
                }
                if !self.eq.is_null() {
                    (api.gst_object_unref)(self.eq);
                }
                if !self.gain.is_null() {
                    (api.gst_object_unref)(self.gain);
                }
                if !self.playbin.is_null() {
                    (api.gst_object_unref)(self.playbin);
                }
            }
        }
    }
}

impl GstSlot {
    fn create(gains: &[f64; 5], norm_enabled: bool) -> Result<Self, String> {
        let api = gst_api()?;
        unsafe {
            let playbin = (api.gst_element_factory_make)(
                c"playbin".as_ptr(),
                ptr::null(),
            );
            if playbin.is_null() {
                return Err("GStreamer playbin element unavailable".to_string());
            }

            let mut gerr: *mut c_void = ptr::null_mut();
            let desc = b"audioconvert ! audio/x-raw,format=F32LE ! equalizer-nbands name=onyx_eq num-bands=5 ! level interval=20000000 ! volume name=onyx_gain ! spectrum name=onyx_spec bands=512 threshold=-68 interval=25000000 post-messages=true message-magnitude=true ! audioconvert\0";
            let filter_bin = (api.gst_parse_bin_from_description)(
                desc.as_ptr() as *const c_char,
                1,
                &mut gerr,
            );
            if filter_bin.is_null() {
                if !gerr.is_null() {
                    (api.g_error_free)(gerr);
                }
                (api.gst_object_unref)(playbin);
                return Err("GStreamer equalizer-nbands / level / volume unavailable".to_string());
            }

            let eq = (api.gst_bin_get_by_name)(filter_bin, c"onyx_eq".as_ptr());
            let gain = (api.gst_bin_get_by_name)(filter_bin, c"onyx_gain".as_ptr());
            if eq.is_null() || gain.is_null() {
                if !eq.is_null() {
                    (api.gst_object_unref)(eq);
                }
                if !gain.is_null() {
                    (api.gst_object_unref)(gain);
                }
                (api.gst_object_unref)(filter_bin);
                (api.gst_object_unref)(playbin);
                return Err("Failed to locate GStreamer EQ/volume nodes".to_string());
            }

            (api.g_object_set)(
                playbin,
                c"audio-filter".as_ptr(),
                filter_bin,
                c"flags".as_ptr(),
                (GST_PLAY_FLAG_AUDIO | GST_PLAY_FLAG_SOFT_VOLUME) as c_int,
                ptr::null::<c_char>(),
            );

            let bus = (api.gst_element_get_bus)(playbin);
            let slot = Self {
                playbin,
                eq,
                gain,
                norm: Normalizer { enabled: norm_enabled, gain_db: 0.0 },
                bus,
                src: String::new(),
                paused: true,
                ended: false,
                error: None,
                volume: 0.8,
                muted: false,
                position_s: 0.0,
                duration_s: 0.0,
                pending_seek: None,
                deferred_seek: None,
                spectrum: [0.0; 24],
                spec_queue: VecDeque::with_capacity(128),
                has_spectrum: false,
            };
            slot.configure_bands(gains);
            Ok(slot)
        }
    }

    fn configure_bands(&self, gains: &[f64; 5]) {
        let Ok(api) = gst_api() else { return };
        unsafe {
            for (i, &(band_type, freq, bw)) in EQ_BAND_CONFIGS.iter().enumerate() {
                let band = (api.gst_child_proxy_get_child_by_index)(self.eq, i as c_uint);
                if band.is_null() {
                    continue;
                }
                let g = gains[i].clamp(-12.0, 12.0) as c_double;
                (api.g_object_set)(
                    band,
                    c"type".as_ptr(),
                    band_type,
                    c"freq".as_ptr(),
                    freq as c_double,
                    c"bandwidth".as_ptr(),
                    bw as c_double,
                    c"gain".as_ptr(),
                    g,
                    ptr::null::<c_char>(),
                );
                (api.gst_object_unref)(band);
            }
        }
    }

    fn apply_eq_gains(&self, gains: &[f64; 5]) {
        let Ok(api) = gst_api() else { return };
        unsafe {
            for (i, &gain) in gains.iter().enumerate() {
                let band = (api.gst_child_proxy_get_child_by_index)(self.eq, i as c_uint);
                if band.is_null() {
                    continue;
                }
                let g = gain.clamp(-12.0, 12.0) as c_double;
                (api.g_object_set)(
                    band,
                    c"gain".as_ptr(),
                    g,
                    ptr::null::<c_char>(),
                );
                (api.gst_object_unref)(band);
            }
        }
    }

    fn set_gain(&self, api: &GstApi, gain: f64) {
        unsafe {
            (api.g_object_set)(
                self.gain,
                c"volume".as_ptr(),
                gain,
                ptr::null::<c_char>(),
            );
        }
    }

    fn update_norm(&mut self, api: &GstApi, structure: *const c_void) {
        if !self.norm.enabled && self.norm.gain_db == 0.0 {
            return;
        }
        // The bus message owns the array until poll_state unreferences it.
        unsafe {
            let rms = (api.gst_structure_get_value)(structure, c"rms".as_ptr());
            if rms.is_null() {
                return;
            }
            let channels = (api.g_value_get_boxed)(rms);
            if channels.is_null() {
                return;
            }
            let mut loudest = -120.0_f64;
            for i in 0..(*channels).n_values {
                let value = (api.g_value_array_get_nth)(channels, i);
                loudest = loudest.max((api.g_value_get_double)(value));
            }
            let gain = self.norm.update(loudest);
            self.set_gain(api, gain);
        }
    }

    fn apply_volume(&mut self, volume: f64, muted: bool) {
        self.volume = volume.clamp(0.0, 1.0);
        self.muted = muted;
        let Ok(api) = gst_api() else { return };
        unsafe {
            (api.g_object_set)(
                self.playbin,
                c"volume".as_ptr(),
                self.volume as c_double,
                c"mute".as_ptr(),
                if self.muted { 1 as c_int } else { 0 as c_int },
                ptr::null::<c_char>(),
            );
        }
    }

    fn set_src(&mut self, uri: &str) -> Result<(), String> {
        let api = gst_api()?;
        let c_uri = CString::new(uri).map_err(|_| "Invalid URI".to_string())?;
        let mut flags = GST_PLAY_FLAG_AUDIO | GST_PLAY_FLAG_SOFT_VOLUME;
        // Progressive MP4 needs a seekable buffer. Reset the flags when reusing the slot for HLS.
        if tauri::Url::parse(uri).is_ok_and(|url| crate::auth_server::is_registered_stream_url(&url)) {
            flags |= GST_PLAY_FLAG_DOWNLOAD;
        }
        unsafe {
            (api.gst_element_set_state)(self.playbin, GST_STATE_NULL);
            if !self.bus.is_null() {
                let mask = GST_MESSAGE_EOS | GST_MESSAGE_ERROR | GST_MESSAGE_ELEMENT;
                loop {
                    let old = (api.gst_bus_pop_filtered)(self.bus, mask);
                    if old.is_null() {
                        break;
                    }
                    (api.gst_mini_object_unref)(old);
                }
            }
            self.norm.gain_db = 0.0;
            self.set_gain(api, 1.0);
            (api.g_object_set)(
                self.playbin,
                c"flags".as_ptr(),
                flags as c_int,
                c"uri".as_ptr(),
                c_uri.as_ptr(),
                ptr::null::<c_char>(),
            );
            (api.gst_element_set_state)(self.playbin, GST_STATE_READY);
        }
        self.src = uri.to_string();
        self.paused = true;
        self.ended = false;
        self.error = None;
        self.position_s = 0.0;
        self.duration_s = 0.0;
        self.pending_seek = None;
        self.deferred_seek = None;
        self.spectrum = [0.0; 24];
        self.spec_queue.clear();
        self.has_spectrum = false;
        Ok(())
    }

    fn play(&mut self) {
        if self.src.is_empty() {
            return;
        }
        if let Ok(api) = gst_api() {
            unsafe {
                if self.ended {
                    (api.gst_element_seek_simple)(
                        self.playbin,
                        GST_FORMAT_TIME,
                        GST_SEEK_FLAG_FLUSH | GST_SEEK_FLAG_KEY_UNIT,
                        0,
                    );
                    self.position_s = 0.0;
                }
                (api.gst_element_set_state)(self.playbin, GST_STATE_PLAYING);
            }
            self.paused = false;
            self.ended = false;
            self.error = None;
        }
    }

    fn pause(&mut self) {
        if let Ok(api) = gst_api() {
            unsafe {
                (api.gst_element_set_state)(self.playbin, GST_STATE_PAUSED);
            }
            self.paused = true;
        }
    }

    fn stop(&mut self) {
        if let Ok(api) = gst_api() {
            unsafe {
                (api.gst_element_set_state)(self.playbin, GST_STATE_NULL);
            }
        }
        self.src.clear();
        self.paused = true;
        self.ended = false;
        self.error = None;
        self.position_s = 0.0;
        self.duration_s = 0.0;
        self.pending_seek = None;
        self.deferred_seek = None;
        self.spectrum = [0.0; 24];
        self.spec_queue.clear();
        self.has_spectrum = false;
    }

    fn try_gst_seek(&self, time_s: f64) -> bool {
        let Ok(api) = gst_api() else { return false };
        unsafe {
            let ns = (time_s * 1_000_000_000.0) as i64;
            if (api.gst_element_seek_simple)(
                self.playbin,
                GST_FORMAT_TIME,
                GST_SEEK_FLAG_FLUSH | GST_SEEK_FLAG_ACCURATE,
                ns,
            ) != 0
            {
                return true;
            }
            (api.gst_element_seek_simple)(
                self.playbin,
                GST_FORMAT_TIME,
                GST_SEEK_FLAG_FLUSH | GST_SEEK_FLAG_KEY_UNIT,
                ns,
            ) != 0
        }
    }

    fn seek(&mut self, time_s: f64) {
        let max_s = if self.duration_s > 0.0 {
            (self.duration_s - 0.05).max(0.0)
        } else {
            f64::MAX
        };
        let clamped = time_s.max(0.0).min(max_s);
        let now = Instant::now();
        let sought_now = self.duration_s > 0.0 && self.try_gst_seek(clamped);
        self.position_s = clamped;
        self.ended = false;
        self.pending_seek = Some((clamped, now));
        self.deferred_seek = if sought_now { None } else { Some((clamped, now)) };
        self.spec_queue.clear();
    }

    fn poll_state(&mut self) -> LinuxAudioState {
        if let Ok(api) = gst_api() {
            unsafe {
                if !self.bus.is_null() {
                    let mask = GST_MESSAGE_EOS | GST_MESSAGE_ERROR | GST_MESSAGE_ELEMENT;
                    loop {
                        let msg = (api.gst_bus_pop_filtered)(self.bus, mask);
                        if msg.is_null() {
                            break;
                        }
                        let st = (api.gst_message_get_structure)(msg);
                        if st.is_null() {
                            self.ended = true;
                            self.paused = true;
                            (api.gst_element_set_state)(self.playbin, GST_STATE_PAUSED);
                        } else if (api.gst_structure_has_name)(
                            st,
                            c"GstMessageError".as_ptr(),
                        ) != 0
                        {
                            let mut gerr: *mut GError = ptr::null_mut();
                            let mut dbg: *mut c_char = ptr::null_mut();
                            (api.gst_message_parse_error)(msg, &mut gerr, &mut dbg);
                            let err_text = if !gerr.is_null() && !(*gerr).message.is_null() {
                                CStr::from_ptr((*gerr).message).to_string_lossy().into_owned()
                            } else {
                                "GStreamer playback error".to_string()
                            };
                            if !gerr.is_null() {
                                (api.g_error_free)(gerr as *mut c_void);
                            }
                            if !dbg.is_null() {
                                (api.g_free)(dbg as *mut c_void);
                            }
                            self.error = Some(err_text);
                            self.paused = true;
                            (api.gst_element_set_state)(self.playbin, GST_STATE_NULL);
                        } else if (api.gst_structure_has_name)(
                            st,
                            c"level".as_ptr(),
                        ) != 0
                        {
                            self.update_norm(api, st);
                        } else if (api.gst_structure_has_name)(
                            st,
                            c"spectrum".as_ptr(),
                        ) != 0
                        {
                            let mut stream_ns: u64 = 0;
                            let has_ts = (api.gst_structure_get_uint64)(
                                st,
                                c"stream-time".as_ptr(),
                                &mut stream_ns,
                            ) != 0;
                            let mag_val = (api.gst_structure_get_value)(
                                st,
                                c"magnitude".as_ptr(),
                            );
                            if !mag_val.is_null() {
                                let count = (api.gst_value_list_get_size)(mag_val) as usize;
                                if count >= 16 {
                                    let bin_hz = 22050.0 / (count as f64);
                                    let ratio: f64 = (700.0 + 15000.0) / (700.0 + 35.0);
                                    let mut frame = [0.0f32; 24];
                                    for (i, slot_bin) in frame.iter_mut().enumerate() {
                                        let lo = 700.0
                                            * ((1.0 + 35.0 / 700.0)
                                                * ratio.powf((i as f64) / 24.0)
                                                - 1.0);
                                        let hi = 700.0
                                            * ((1.0 + 35.0 / 700.0)
                                                * ratio.powf(((i + 1) as f64) / 24.0)
                                                - 1.0);
                                        let first = ((lo / bin_hz).floor() as usize).min(count - 1);
                                        let end = ((hi / bin_hz).ceil() as usize)
                                            .max(first + 1)
                                            .min(count);
                                        let mut peak = -64.0f32;
                                        for b in first..end {
                                            let gv = (api.gst_value_list_get_value)(
                                                mag_val,
                                                b as c_uint,
                                            );
                                            if !gv.is_null() {
                                                let db = (api.g_value_get_float)(gv);
                                                if db > peak {
                                                    peak = db;
                                                }
                                            }
                                        }
                                        *slot_bin = ((peak + 64.0) / 48.0).clamp(0.0, 1.0);
                                    }
                                    if has_ts {
                                        let frame_t = (stream_ns as f64) / 1_000_000_000.0 + 0.0125;
                                        let stale_pre_seek = self.pending_seek.is_some_and(|(target, _)| {
                                            (frame_t - target).abs() > 1.5
                                        });
                                        if !stale_pre_seek {
                                            if let Some(&(back_t, _)) = self.spec_queue.back() {
                                                if frame_t + 0.5 < back_t {
                                                    self.spec_queue.clear();
                                                }
                                            }
                                            if self.spec_queue.len() >= 160 {
                                                self.spec_queue.pop_front();
                                            }
                                            self.spec_queue.push_back((frame_t, frame));
                                        }
                                    } else {
                                        self.spectrum = frame;
                                    }
                                    self.has_spectrum = true;
                                }
                            }
                        }
                        (api.gst_mini_object_unref)(msg);
                    }
                }

                if !self.src.is_empty() && self.error.is_none() {
                    let mut dur_ns: i64 = -1;
                    if (api.gst_element_query_duration)(self.playbin, GST_FORMAT_TIME, &mut dur_ns) != 0
                        && dur_ns > 0
                    {
                        self.duration_s = (dur_ns as f64) / 1_000_000_000.0;
                    }
                    if self.duration_s > 0.0 {
                        if let Some((target, started_at)) = self.deferred_seek {
                            let max_s = (self.duration_s - 0.05).max(0.0);
                            let clamped = target.max(0.0).min(max_s);
                            if self.try_gst_seek(clamped) {
                                self.deferred_seek = None;
                                self.pending_seek = Some((clamped, Instant::now()));
                                self.position_s = clamped;
                                self.spec_queue.clear();
                            } else if started_at.elapsed() >= Duration::from_secs(8) {
                                self.deferred_seek = None;
                            }
                        }
                    }
                    let mut pos_ns: i64 = -1;
                    if (api.gst_element_query_position)(self.playbin, GST_FORMAT_TIME, &mut pos_ns) != 0
                        && pos_ns >= 0
                    {
                        let queried_s = (pos_ns as f64) / 1_000_000_000.0;
                        if self.deferred_seek.is_some() {
                            if let Some((target, _)) = self.pending_seek {
                                self.position_s = target;
                            }
                        } else if let Some((target, started_at)) = self.pending_seek {
                            if (queried_s - target).abs() <= 1.2
                                || started_at.elapsed() >= Duration::from_millis(1200)
                            {
                                self.pending_seek = None;
                                self.position_s = queried_s;
                            } else {
                                self.position_s = target;
                            }
                        } else {
                            self.position_s = queried_s;
                        }
                    } else if let Some((target, started_at)) = self.pending_seek {
                        if self.deferred_seek.is_none()
                            && started_at.elapsed() >= Duration::from_millis(1200)
                        {
                            self.pending_seek = None;
                        } else {
                            self.position_s = target;
                        }
                    }
                }
            }
        }
        if !self.spec_queue.is_empty() {
            while self.spec_queue.len() >= 2 && self.spec_queue[1].0 <= self.position_s {
                self.spec_queue.pop_front();
            }
            if self.spec_queue.len() >= 2 {
                let (t0, ref s0) = self.spec_queue[0];
                let (t1, ref s1) = self.spec_queue[1];
                if self.position_s <= t0 {
                    self.spectrum = *s0;
                } else if t1 > t0 {
                    let a = ((self.position_s - t0) / (t1 - t0)).clamp(0.0, 1.0) as f32;
                    for i in 0..24 {
                        self.spectrum[i] = s0[i] + (s1[i] - s0[i]) * a;
                    }
                } else {
                    self.spectrum = *s1;
                }
            } else if let Some((_, only)) = self.spec_queue.front() {
                self.spectrum = *only;
            }
        }
        LinuxAudioState {
            position: self.position_s,
            duration: self.duration_s,
            paused: self.paused,
            ended: self.ended,
            error: self.error.clone(),
            spectrum: if self.paused || !self.has_spectrum {
                Vec::new()
            } else {
                self.spectrum.to_vec()
            },
        }
    }
}

    #[test]
    fn normalization_is_linked_linear_gain_with_smooth_bypass() {
        let mut norm = Normalizer::default();
        assert_eq!(norm.update(-3.0), 1.0);
        norm.enabled = true;
        assert_eq!(norm.update(-32.0), 1.0);
        for _ in 0..150 {
            let previous = norm.gain_db;
            assert!(norm.update(-4.0) <= 1.0);
            assert!((previous - norm.gain_db).abs() <= 0.151);
        }
        assert!((norm.gain_db + 7.8).abs() < 0.01);
        norm.enabled = false;
        for _ in 0..160 {
            norm.update(-4.0);
        }
        assert_eq!(norm.gain_db, 0.0);
    }

    #[cfg(test)]
    pub fn test_gain_db() -> f64 {
        engine().lock().unwrap().slots[0].as_ref().unwrap().norm.gain_db
    }

    struct LinuxAudioEngine {
        slots: [Option<GstSlot>; 2],
        eq_gains: [f64; 5],
        norm_enabled: bool,
    }

    impl Default for LinuxAudioEngine {
        fn default() -> Self {
            Self {
                slots: [None, None],
                eq_gains: [0.0; 5],
                norm_enabled: false,
            }
        }
    }

    static ENGINE: OnceLock<Mutex<LinuxAudioEngine>> = OnceLock::new();

    fn engine() -> &'static Mutex<LinuxAudioEngine> {
        ENGINE.get_or_init(|| Mutex::new(LinuxAudioEngine::default()))
    }

    fn ensure_slot(guard: &mut LinuxAudioEngine, slot_idx: usize) -> Result<&mut GstSlot, String> {
        if slot_idx >= 2 {
            return Err("Invalid audio slot".to_string());
        }
        if guard.slots[slot_idx].is_none() {
            let slot = GstSlot::create(&guard.eq_gains, guard.norm_enabled)?;
            guard.slots[slot_idx] = Some(slot);
        }
        Ok(guard.slots[slot_idx].as_mut().unwrap())
    }

    pub fn init() -> Result<bool, String> {
        let mut guard = engine().lock().map_err(|e| e.to_string())?;
        ensure_slot(&mut guard, 0)?;
        Ok(true)
    }

    pub fn set_src(slot: usize, uri: String) -> Result<(), String> {
        let mut guard = engine().lock().map_err(|e| e.to_string())?;
        let s = ensure_slot(&mut guard, slot)?;
        s.set_src(&uri)
    }

    pub fn play(slot: usize) -> Result<(), String> {
        let mut guard = engine().lock().map_err(|e| e.to_string())?;
        let s = ensure_slot(&mut guard, slot)?;
        s.play();
        Ok(())
    }

    pub fn pause(slot: usize) -> Result<(), String> {
        let mut guard = engine().lock().map_err(|e| e.to_string())?;
        if let Some(s) = guard.slots.get_mut(slot).and_then(|x| x.as_mut()) {
            s.pause();
        }
        Ok(())
    }

    pub fn stop(slot: usize) -> Result<(), String> {
        let mut guard = engine().lock().map_err(|e| e.to_string())?;
        if let Some(s) = guard.slots.get_mut(slot).and_then(|x| x.as_mut()) {
            s.stop();
        }
        Ok(())
    }

    pub fn seek(slot: usize, time_s: f64) -> Result<(), String> {
        let mut guard = engine().lock().map_err(|e| e.to_string())?;
        if let Some(s) = guard.slots.get_mut(slot).and_then(|x| x.as_mut()) {
            s.seek(time_s);
        }
        Ok(())
    }

    pub fn set_volume(slot: usize, volume: f64, muted: bool) -> Result<(), String> {
        let mut guard = engine().lock().map_err(|e| e.to_string())?;
        let s = ensure_slot(&mut guard, slot)?;
        s.apply_volume(volume, muted);
        Ok(())
    }

    pub fn set_eq(gains: [f64; 5]) -> Result<(), String> {
        let mut guard = engine().lock().map_err(|e| e.to_string())?;
        guard.eq_gains = gains;
        for s in guard.slots.iter().flatten() {
            s.apply_eq_gains(&gains);
        }
        Ok(())
    }

    pub fn set_norm(enabled: bool) -> Result<(), String> {
        let mut guard = engine().lock().map_err(|e| e.to_string())?;
        guard.norm_enabled = enabled;
        for s in guard.slots.iter_mut().flatten() {
            s.norm.enabled = enabled;
        }
        Ok(())
    }

    pub(crate) fn playing_source(slot: usize) -> Option<String> {
        let guard = engine().lock().ok()?;
        let active = guard.slots.get(slot)?.as_ref()?;
        (!active.paused && !active.ended && active.error.is_none()).then(|| active.src.clone())
    }

    pub fn get_state(slot: usize) -> Result<LinuxAudioState, String> {
        let mut guard = engine().lock().map_err(|e| e.to_string())?;
        if let Some(s) = guard.slots.get_mut(slot).and_then(|x| x.as_mut()) {
            Ok(s.poll_state())
        } else {
            Ok(LinuxAudioState {
                position: 0.0,
                duration: 0.0,
                paused: true,
                ended: false,
                error: None,
                spectrum: Vec::new(),
            })
        }
    }
}

#[tauri::command]
pub fn linux_audio_init() -> Result<bool, String> {
    #[cfg(target_os = "linux")]
    {
        imp::init()
    }
    #[cfg(not(target_os = "linux"))]
    {
        Ok(false)
    }
}

#[tauri::command]
pub fn linux_audio_set_src(slot: usize, uri: String) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        imp::set_src(slot, uri)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (slot, uri);
        Err("Linux audio backend is only available on Linux".to_string())
    }
}

#[tauri::command]
pub fn linux_audio_play(slot: usize) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        imp::play(slot)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = slot;
        Ok(())
    }
}

#[tauri::command]
pub fn linux_audio_pause(slot: usize) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        imp::pause(slot)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = slot;
        Ok(())
    }
}

#[tauri::command]
pub fn linux_audio_stop(slot: usize) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        imp::stop(slot)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = slot;
        Ok(())
    }
}

#[tauri::command]
pub fn linux_audio_seek(slot: usize, time_s: f64) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        imp::seek(slot, time_s)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (slot, time_s);
        Ok(())
    }
}

#[tauri::command]
pub fn linux_audio_set_volume(slot: usize, volume: f64, muted: bool) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        imp::set_volume(slot, volume, muted)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (slot, volume, muted);
        Ok(())
    }
}

#[tauri::command]
pub fn linux_audio_set_eq(gains: [f64; 5]) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        imp::set_eq(gains)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = gains;
        Ok(())
    }
}

#[tauri::command]
pub fn linux_audio_set_norm(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        imp::set_norm(enabled)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = enabled;
        Ok(())
    }
}

#[tauri::command]
pub fn linux_audio_get_state(slot: usize) -> Result<LinuxAudioState, String> {
    #[cfg(target_os = "linux")]
    {
        imp::get_state(slot)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = slot;
        Ok(LinuxAudioState {
            position: 0.0,
            duration: 0.0,
            paused: true,
            ended: false,
            error: None,
            spectrum: Vec::new(),
        })
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn test_linux_gstreamer_eq_and_norm_init() {
        assert!(linux_audio_init().expect("GStreamer playbin + equalizer-nbands should init"));
        linux_audio_set_eq([6.0, -3.0, 0.0, 3.0, 6.0]).expect("set_eq should succeed");
        linux_audio_set_norm(true).expect("set_norm(true) should succeed");
        linux_audio_set_norm(false).expect("set_norm(false) should succeed");
        linux_audio_set_volume(0, 0.5, false).expect("set_volume should succeed");
        let st = linux_audio_get_state(0).expect("get_state should succeed");
        assert!(st.paused);
        assert_eq!(st.error, None);
        let sr = 22050u32;
        let n = sr;
        let data_len = n * 2;
        let mut wav = Vec::with_capacity(44 + data_len as usize);
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data_len).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&sr.to_le_bytes());
        wav.extend_from_slice(&(sr * 2).to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_len.to_le_bytes());
        for i in 0..n {
            let s = ((2.0 * std::f64::consts::PI * 440.0 * (i as f64) / (sr as f64)).sin()
                * 24000.0) as i16;
            wav.extend_from_slice(&s.to_le_bytes());
        }
        let mut tmp = tempfile::Builder::new()
            .suffix(".wav")
            .tempfile()
            .expect("create temp wav");
        std::io::Write::write_all(&mut tmp, &wav).expect("write wav");
        let uri = format!("file://{}", tmp.path().display());
        // A restored track must be able to buffer and seek without audible playback.
        linux_audio_set_volume(1, 0.0, true).unwrap();
        linux_audio_set_src(1, uri.clone()).unwrap();
        linux_audio_pause(1).unwrap();
        linux_audio_seek(1, 0.4).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        loop {
            let state = linux_audio_get_state(1).unwrap();
            assert!(state.paused && state.error.is_none());
            if state.duration > 0.0 && (state.position - 0.4).abs() < 0.05 {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "preroll timed out");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        linux_audio_play(1).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(linux_audio_get_state(1).unwrap().position > 0.4);
        linux_audio_stop(1).unwrap();
        linux_audio_set_volume(0, 0.0, true).expect("mute");
        linux_audio_set_src(0, uri).expect("set_src");
        linux_audio_set_norm(true).expect("enable normalization");
        linux_audio_play(0).expect("play");
        std::thread::sleep(std::time::Duration::from_millis(300));
        let st2 = linux_audio_get_state(0).expect("state2");
        assert!(imp::test_gain_db() < 0.0, "loud tone should be attenuated");
        linux_audio_set_norm(false).expect("disable normalization");
        assert_eq!(st2.spectrum.len(), 24);
        assert!(
            st2.spectrum.iter().any(|&v| v > 0.1),
            "expected active spectrum: {:?}",
            st2.spectrum
        );
        linux_audio_stop(0).expect("stop should succeed");
    }
}
