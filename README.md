# ТЕТО ТЕПЕРЬ ПЕРЕПИСАНА НА РАСТ 🥖

**mini Teto** — маленький питомец-химера на рабочем столе. Полностью переписана на **чистом Rust** — без Python, GTK и Cairo.

- **Wayland** (KDE Plasma, Hyprland, sway, niri, river, labwc и др.): прозрачные layer-shell поверхности на каждый монитор, ввод только по Тете, пузырю и багету.
- **X11 / XWayland**: прозрачное overlay-окно через X11 ARGB visual + Shape input region.
- **Windows**: нативное Win32 layered-окно (UpdateLayeredWindow), без GTK runtime.
- Спрайты (11 PNG) встроены в бинарник; свой скин можно положить в `~/.config/mini-teto/skin/`.

## Что умеет

- Тык — реплики и звук, 5 быстрых тыков — «обида».
- Колёсико — погладить (сердечки, `wink`).
- Потянуть и отпустить — бросок с инерцией, отскоками, приземлением и выбором монитора.
- Правый клик — меню: громкость, голос, покормить, поболтать, спеть, размер, угол, язык, спрятаться, выйти.
- Кормление: багет следует за курсором, Тето прыгает за ним; 3 багета насыщают.
- Голод: сытость падает за 3 часа, напоминания всё чаще.
- Настроение: сон, танец под MPRIS-музыку (Linux), пение (11 песен), еда, головокружение.
- Реакции на зарядку/низкий заряд батареи и высокую нагрузку CPU.
- Напоминания о сне ночью и после долгого простоя.
- Голос — бесшовный цикл встроенного фрагмента `assets/teto_repeating_fragment.wav` во время печати текста; пение — синтезированные мелодии.

## Сборка и установка

### Linux

```bash
cargo build --release          # target/release/mini-teto
./install.sh                   # в ~/.local/bin + автозапуск
./install.sh --no-autostart
./install.sh --uninstall
```

Нужен только Rust/Cargo. Звук на Linux идёт через `pw-cat`, `pacat` или `aplay` — что найдётся.

### Windows (из Linux через Wine)

```bash
bash wine-build.sh
```

Результат — `dist/mini-teto-windows/mini-teto.exe` (один файл, спрайты внутри, GTK DLL не нужны).
На Windows также можно собрать в MSYS2 MINGW64: `bash windows/build.sh` или `windows\build.bat`.

## Команды

```bash
mini-teto                # запустить (или помахать уже запущенной)
mini-teto say привет     # сказать текст
mini-teto sing | feed | eat | poke | menu | home
mini-teto fling [vx vy]  # бросить
mini-teto hide [минут] / show
mini-teto quit
```

На Windows: `mini-teto.exe say "готово!"`. Команды передаются через Unix socket (Linux) или loopback TCP 47625 (Windows).

## Настройки

`~/.config/mini-teto/config.json` (Windows: `%APPDATA%\mini-teto\config.json`):

| ключ | значения |
|---|---|
| `scale` | размер, 2–9 |
| `side` | `"right"` / `"left"` |
| `lang` | `"auto"`, `"ru"`, `"en"` |
| `volume` | 0.0–1.0 |
| `chatter` | `"quiet"` / `"normal"` / `"chatty"` |
| `monitor` | номер монитора (`-1` — основной) |
| `x11_managed` | X11: управляемое окно вместо override-redirect |

Состояние (сытость, любовь) — `~/.local/state/mini-teto/state.json` (Windows: `%LOCALAPPDATA%\mini-teto\state.json`).

## Спрайты и скин

Стандартные 11 PNG (29×31, имена `idle`, `blink`, `talk`, `happy`, `sleep`, `shock`, `dizzy`, `cheer`, `wink`, `eat`, `chew`) вшиты в бинарник из `sprites/`.
Свой скин: положи PNG с теми же именами в `~/.config/mini-teto/skin/` (Windows: `%APPDATA%\mini-teto\skin\`).

## Если что-то не так

- Linux: запусти `mini-teto` из терминала и посмотри вывод.
- Переменные: `MINI_TETO_BACKEND=layer|x11` — форсировать backend, `MINI_TETO_SOCKET=...` — свой socket.
- Нет звука — проверь ползунок громкости и наличие `pw-cat`/`pacat`/`aplay`.
- MPRIS-танцы работают на Linux (zbus); на Windows медиа-сессия пока не подключена.

---

*Based on the code of [tetoOS](https://github.com/saxxumm/tetoOS) by [saxxumm](https://github.com/saxxumm).*
