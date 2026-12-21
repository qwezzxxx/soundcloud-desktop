<p align="center">
  <img src="screenshots/onyx-vinyl.png" width="100%" alt="ONYX">
</p>

<p align="center"><strong>Неофициальный плеер SoundCloud для Windows и Linux</strong><br>
Слушай любимые треки без сети, открывай новую музыку в «Моей волне» и подпевай в караоке.</p>

<p align="center">
  <a href="https://github.com/qwezzxxx/soundcloud-desktop/releases/latest/download/onyx-portable.exe"><img src="screenshots/get-windows.png" width="162" alt="Скачать ONYX для Windows"></a>
  &nbsp;
  <a href="#linux"><img src="screenshots/get-linux.png" width="162" alt="Выбрать пакет ONYX для Linux"></a>
</p>

<p align="center">
  <a href="https://github.com/qwezzxxx/soundcloud-desktop/releases/latest"><img alt="Последний релиз" src="https://img.shields.io/github/v/release/qwezzxxx/soundcloud-desktop?label=release&amp;color=e85827"></a>
  <a href="https://github.com/qwezzxxx/soundcloud-desktop/releases"><img alt="Всего скачиваний файлов релизов" src="https://img.shields.io/github/downloads/qwezzxxx/soundcloud-desktop/total?color=555d68"></a>
  <a href="https://github.com/qwezzxxx/soundcloud-desktop/actions/workflows/dev-windows.yml"><img alt="Сборка Windows в dev" src="https://github.com/qwezzxxx/soundcloud-desktop/actions/workflows/dev-windows.yml/badge.svg?branch=dev"></a>
  <a href="https://github.com/qwezzxxx/soundcloud-desktop/actions/workflows/dev-appimage.yml"><img alt="Сборка AppImage в dev" src="https://github.com/qwezzxxx/soundcloud-desktop/actions/workflows/dev-appimage.yml/badge.svg?branch=dev"></a>
</p>

<p align="center"><a href="#установка">Установка</a> · <a href="#первый-запуск">Первый запуск</a> · <a href="#галерея">Галерея</a> · <a href="#управление">Управление</a> · <a href="https://github.com/qwezzxxx/soundcloud-desktop/releases">Все версии</a></p>

[![Главная ONYX в теме Pure OLED с подборками по трекам](screenshots/onyx-home.png)](screenshots/onyx-home.png)

## Первый запуск

1. **Подключи SoundCloud.** Выбери «Войти по токену». Проверь профиль в разделе «Настройки → Аккаунт». Никому не передавай токен.
2. **Включи музыку.** Открой «Liked Songs → Слушать всё» или вставь ссылку на трек в поиск. Нажми на имя исполнителя в плеере, чтобы открыть его альбомы.
3. **Собери очередь.** Запусти радио по треку или выбери настроение в «Моей волне». В «Эфире волны» видно, что заиграет дальше.

## Галерея

<table>
<tr>
<td width="50%" valign="top"><a href="screenshots/onyx-my-wave.png"><img src="screenshots/onyx-my-wave.png" width="100%" alt="Моя волна"></a><br><strong>Моя волна</strong><br>Выбирай настроение и меняй треки в эфире.</td>
<td width="50%" valign="top"><a href="screenshots/onyx-liked.png"><img src="screenshots/onyx-liked.png" width="100%" alt="Любимые треки"></a><br><strong>Любимые треки</strong><br>Сохраняй музыку для прослушивания без сети.</td>
</tr>
<tr>
<td width="50%" valign="top"><a href="screenshots/onyx-themes.png"><img src="screenshots/onyx-themes.png" width="100%" alt="Оформление"></a><br><strong>Оформление</strong><br>Выбирай тему, обои и цвет кнопок.</td>
<td width="50%" valign="top"><a href="screenshots/onyx-sound.png"><img src="screenshots/onyx-sound.png" width="100%" alt="Звук и караоке"></a><br><strong>Звук и караоке</strong><br>Настраивай плавный переход и распознавание слов.</td>
</tr>
</table>

## Управление

Нажми на заголовок раздела, чтобы открыть подсказки.

<details>
<summary><strong>Лайки, офлайн-библиотека и экспорт</strong></summary>

ONYX сначала сохраняет лайки на устройстве. Если связь прервалась, плеер повторит отправку изменений при следующей синхронизации. Причину задержки можно увидеть, наведя курсор на статус в библиотеке.

Если снять лайк только на сайте SoundCloud, трек останется в ONYX. Чтобы убрать его из локальной библиотеки, сними лайк в самом плеере. Гостевые лайки остаются на устройстве.

Для прослушивания без сети выбери «Скачать для офлайна». Сохранённые записи появятся в офлайн-библиотеке.

В разделе «Настройки → Аккаунт» можно скачать список лайков в JSON или скопировать названия треков и исполнителей. JSON содержит сведения о треках без аудиофайлов.

</details>

<details>
<summary><strong>Караоке и синхронизация текста</strong></summary>

Открой текст из плеера. Строки с таймингами подсвечиваются по ходу песни. Если готовых таймингов нет, включи Whisper в разделе «Настройки → Звук и караоке». При первом запуске может понадобиться загрузка модели. «Точное караоке» обрабатывает песню целиком на компьютере.

[![Караоке с подсветкой текущей строки](screenshots/onyx-karaoke.png)](screenshots/onyx-karaoke.png)

</details>

<details>
<summary><strong>Эквалайзер, переходы и Discord</strong></summary>

Нажми на значок ползунков в плеере. В эквалайзере пять полос — 60 Гц, 250 Гц, 1 кГц, 4 кГц и 12 кГц. Попробуй «Чистый вокал», если голос теряется за басом.

В разделе «Настройки → Звук и караоке» выбери длительность перехода от 0 до 10 секунд. При нуле треки сменяются без наложения.

В разделе «Настройки → Discord» включи Rich Presence и выбери, что показывать в профиле — трек, исполнителя или обложку.

</details>

<details>
<summary><strong>Горячие клавиши</strong></summary>

Когда окно ONYX активно, доступны следующие команды. В поле поиска пробел и стрелки служат для редактирования текста.

| Клавиша | Действие |
| --- | --- |
| Пробел | Поставить на паузу или продолжить воспроизведение |
| ← / → | Перемотать на 5 секунд назад или вперёд |
| ↑ / ↓ | Изменить громкость на 5 пунктов |
| M | Выключить или вернуть звук |
| L | Поставить или снять лайк у текущего трека |
| Esc | Выйти из полноэкранного режима караоке |

</details>

## Установка

### Windows

[Скачай портативный ONYX](https://github.com/qwezzxxx/soundcloud-desktop/releases/latest/download/onyx-portable.exe) и запусти файл. Для установки в систему выбери файл с окончанием `-setup.exe` или `.msi` в [последнем релизе](https://github.com/qwezzxxx/soundcloud-desktop/releases/latest).

### Linux

В [последнем релизе](https://github.com/qwezzxxx/soundcloud-desktop/releases/latest) открой **Assets** и скачай пакет для своей системы.

| Система | Файл | Как запустить |
| --- | --- | --- |
| Ubuntu / Debian | `.deb` | Открой файл в менеджере пакетов. |
| Fedora | `.rpm` | Открой файл в менеджере пакетов. |
| Arch и другие дистрибутивы | `.AppImage` | Разреши выполнение файла в его свойствах и запусти его. |
