//! UI strings only. Configuration names and diagnostics remain unchanged.
use std::cell::Cell;
thread_local! { static RUSSIAN:Cell<bool>=const {Cell::new(false)}; }
pub fn set(russian: bool) {
    RUSSIAN.with(|r| r.set(russian));
}
pub fn russian() -> bool {
    RUSSIAN.with(Cell::get)
}
pub fn tr(s: &str) -> &str {
    if !russian() {
        return s;
    }
    match s {
        "Primary" => "Основной",
        "Secondary" => "Дополнительный",
        "None" => "Нет",
        "Disconnected" => "Отключён",
        "No input" => "Нет ввода",
        "Inactive" => "Неактивен",
        "Live" => "Ввод",
        "Draft" => "Черновик",
        "Enabled" => "Включено",
        "Disabled" => "Выключено",
        "Enable" => "Включить",
        "Disable" => "Выключить",
        "Exit" => "Выход",
        "Settings" => "Настройки",
        "Open Portable Joy" => "Открыть Portable Joy",
        "Mode" => "Режим",
        "Back" => "Назад",
        "Edit bindings" => "Биндинги",
        "Apply & save" => "Применить",
        "Discard edits" => "Отменить правки",
        "Unsaved changes" => "Есть несохранённые правки",
        "Input" => "Ввод",
        "Unbound" => "Нет назначения",
        "Show all" => "Показать все",
        "Reset profile" => "Сбросить профиль",
        "Clear profile" => "Очистить профиль",
        "Copy Primary" => "Копировать основной",
        "Find by input" => "Найти по нажатию",
        "Cancel capture" => "Отмена поиска",
        "Visual selector" => "Выбор на геймпаде",
        "Copy profile from…" => "Копировать профиль…",
        "Overlay" => "Оверлей",
        "Appearance" => "Оформление",
        "Dark" => "Тёмная",
        "Light" => "Светлая",
        "Language" => "Язык",
        "Theme" => "Тема",
        "Top left" => "Сверху слева",
        "Top right" => "Сверху справа",
        "Bottom left" => "Снизу слева",
        "Bottom right" => "Снизу справа",
        "Scale" => "Масштаб",
        "X offset" => "Смещение X",
        "Y offset" => "Смещение Y",
        "Opacity" => "Непрозрачность",
        "Detailed" => "Подробно",
        "Compact" => "Компактно",
        "Use corner" => "По углу",
        "Controller navigation" => "Управление геймпадом",
        "Routing" => "Маршрутизация",
        "Layer" => "Слой",
        "Muted" => "Ввод отключён",
        "P1 preview" => "P1 предпросмотр",
        "P2 preview" => "P2 предпросмотр",
        "Paused" => "Пауза",
        "Waiting for input" => "Нет ввода",
        "Applying…" => "Применение…",
        "Selecting devices" => "Выбор устройств",
        "Cancel session" => "Отменить сеанс",
        "Cancel input session" => "Отменить сеанс",
        "Cycle mode" => "Смена режима",
        "Mute P1 (Dual)" => "Отключить P1 (Dual)",
        "Mute P2 (Dual)" => "Отключить P2 (Dual)",
        "Binding conditions" => "Условия биндингов",
        "Hold layers" => "Слои удержания",
        "Named presets" => "Пресеты",
        "Calibration & polling" => "Калибровка и опрос",
        "Vibration" => "Вибрация",
        "Profile files" => "Файлы профилей",
        "Physical mapping (legacy / SDL3)" => "Физическая раскладка (legacy / SDL3)",
        "Preview draft routing" => "Предпросмотр маршрутизации",
        "Import legacy binds.json" => "Импорт binds.json",
        "Import" => "Импорт",
        "Refresh devices" => "Обновить устройства",
        "Devices & isolation" => "Устройства и изоляция",
        "Reset calibration" => "Сбросить калибровку",
        "Dead zone" => "Мёртвая зона",
        "Gain" => "Усиление",
        "Curve exponent" => "Степень кривой",
        "Circular limit" => "Ограничение радиуса",
        "Left stick" => "Левый стик",
        "Right stick" => "Правый стик",
        "Invert X" => "Инверсия X",
        "Invert Y" => "Инверсия Y",
        "Strength" => "Сила",
        "Import configuration" => "Импорт конфигурации",
        "Export draft" => "Экспорт черновика",
        "JSON path" => "Путь JSON",
        "Name" => "Имя",
        "Choose preset" => "Выбрать пресет",
        "Save new preset" => "Сохранить пресет",
        "Load into draft" => "Загрузить в черновик",
        "Replace preset" => "Заменить пресет",
        "Delete preset" => "Удалить пресет",
        "Require buttons" => "Удерживать кнопки",
        "Direction" => "Направление",
        "Press threshold" => "Порог нажатия",
        "Output strength" => "Сила вывода",
        "Reset rule" => "Сбросить правило",
        "Move up" => "Выше",
        "Remove layer" => "Удалить слой",
        "Hold" => "Удержание",
        "Consume hold buttons" => "Не передавать модификаторы",
        "Copy base bindings" => "Копировать базу",
        "Clear layer" => "Очистить слой",
        "Layer bindings" => "Биндинги слоя",
        "Layer conditions" => "Условия слоя",
        "Add hold layer" => "Добавить слой",
        "Either" => "Любое",
        "Positive" => "Положительное",
        "Negative" => "Отрицательное",
        "Preview" => "Предпросмотр",
        "Select control" => "Выбрать элемент",
        "Target" => "Назначение",
        "Commit" => "Назначить",
        "Controller navigation is available only while output is paused." => {
            "Навигация доступна только при остановленном выводе."
        }
        "D-pad: control / target · LB/RB: mode · X: player · Y: role · A: assign · B: cancel · Start: apply · Back: close" => {
            "D-pad: элемент / назначение · LB/RB: режим · X: игрок · Y: роль · A: назначить · B: отмена · Start: применить · Back: закрыть"
        }
        "Virtual output paused while editing." => "Виртуальный вывод приостановлен.",
        "Press a button or move an axis on the selected controller." => {
            "Нажмите кнопку или отклоните ось выбранного геймпада."
        }
        "Check virtual device visibility" => "Проверить видимость виртуальных устройств",
        "Check macOS permissions" => "Проверить разрешения macOS",
        "Request Input Monitoring" => "Запросить Input Monitoring",
        "Confirm controller" => "Подтвердить контроллер",
        "Test Primary vibration" => "Проверить вибрацию основного",
        "Test Secondary vibration" => "Проверить вибрацию дополнительного",
        "✓ None" => "✓ Нет",
        "✓ Overlay" => "✓ Оверлей",
        "Add binding" => "Добавить биндинг",
        "Remove binding" => "Удалить биндинг",
        "Presets store routing profiles, layers, calibration and universal bindings. Apply & save commits the draft." => {
            "Пресеты хранят профили, слои, калибровку и универсальные биндинги. Нажмите «Применить» для сохранения."
        }
        "Preview universal routing" => "Предпросмотр универсальных биндингов",
        "Simulate press" => "Имитировать нажатие",
        "Simulate axis" => "Имитировать ось",
        "Neutral preview" => "Сбросить предпросмотр",
        "Keyboard, mouse & extra outputs" => "Клавиатура, мышь и дополнительные выходы",
        "Virtual controllers" => "Виртуальные контроллеры",
        "Disable emulation to change the controller count." => {
            "Отключите эмуляцию, чтобы изменить число контроллеров."
        }
        "Mouse full speed" => "Скорость мыши для полного отклонения",
        "Pointer movement is measured in screen units. The cursor is not captured." => {
            "Движение измеряется в экранных единицах. Курсор не захватывается."
        }
        "Add WASD + mouse layout" => "Добавить раскладку WASD + мышь",
        "Use the gamepad editor for P1/P2 gamepad bindings. Extra gamepad routes target P3/P4." => {
            "Биндинги геймпада для P1/P2 находятся в основном редакторе. Дополнительные биндинги направляются в P3/P4."
        }
        "In Split, clear a gamepad control from its base and hold layers before assigning it to P3/P4." => {
            "В Split удалите биндинг из базового профиля и слоёв перед назначением в P3/P4."
        }
        "Arm keyboard / mouse" => "Включить клавиатуру / мышь",
        "Disarm keyboard / mouse" => "Выключить клавиатуру / мышь",
        "Release mapped keys and mouse buttons" => "Отпустите назначенные клавиши и кнопки мыши",
        "Keyboard / mouse armed · Esc to stop" => {
            "Клавиатура / мышь включены · Esc для отключения"
        }
        "Keyboard / mouse off" => "Клавиатура / мышь отключены",
        "-1 = disabled" => "-1 = отключено",
        "A held chord selects a complete alternate profile. Longer chords take priority." => {
            "Удержание комбинации включает отдельный профиль. Более длинная комбинация имеет приоритет."
        }
        "Allow this executable in HidHide:" => "Добавьте этот EXE в список разрешений HidHide:",
        "Check persistent hiding for selected controllers" => {
            "Проверить постоянное скрытие выбранных устройств"
        }
        "Connect an Xbox or DualSense controller via USB or Bluetooth." => {
            "Подключите Xbox или DualSense по USB или Bluetooth."
        }
        "Connect and select a controller to inspect its raw input." => {
            "Подключите и выберите контроллер для просмотра сырых данных."
        }
        "Consume Quick Mute buttons" => "Не передавать кнопки Quick Mute",
        "Copy path" => "Копировать путь",
        "Create raw map" => "Создать раскладку",
        "Either sends the positive direction." => {
            "Любое направление передаёт положительное значение."
        }
        "Feedback follows current player bindings. Shared motors use the strongest request." => {
            "Вибрация следует текущим биндингам. Общие моторы используют наибольшую силу."
        }
        "Forget raw assignment" => "Удалить назначение раскладки",
        "Forward virtual Xbox vibration" => "Передавать вибрацию виртуального Xbox",
        "Generic HID output is not an Xbox controller. GameController may ignore virtual HID devices." => {
            "Виртуальный HID не является Xbox-контроллером. GameController может не распознать устройство."
        }
        "Input filtering does not hide physical controllers from other applications. Configure HidHide if the game receives duplicate input." => {
            "Фильтрация ввода не скрывает контроллеры от других приложений. При двойном вводе настройте HidHide."
        }
        "Invert LY" => "Инверсия LY",
        "Invert RY" => "Инверсия RY",
        "LT positive range" => "Положительный диапазон LT",
        "Off preserves legacy behavior: mute only the target output, forward the button to the other output if bound." => {
            "При выключении сохраняется исходное поведение. Кнопка может передаваться другому игроку, если есть биндинг."
        }
        "Other interfaces and applications already holding open handles may still receive input." => {
            "Другие интерфейсы и приложения с открытыми дескрипторами могут продолжить получать ввод."
        }
        "Presets store all eight routing profiles, layers and calibration. Apply & save commits the draft." => {
            "Пресеты содержат восемь профилей, слои и калибровку. Нажмите «Применить» для сохранения."
        }
        "Pressed:" => "Нажаты:",
        "Preview layer: Base" => "Предпросмотр слоя: базовый",
        "RT positive range" => "Положительный диапазон RT",
        "Raw indices may differ between SDL versions, USB/Bluetooth and operating systems. Verify with the live values before applying. Imported triggers use signed range by default." => {
            "Индексы зависят от версии SDL, способа подключения и ОС. Проверьте значения перед применением. Импортированные триггеры используют знаковый диапазон."
        }
        "Raw maps are shared when assigned to both roles. Changes stay in the draft until applied." => {
            "Обе роли могут использовать общую раскладку. Изменения остаются в черновике до применения."
        }
        "Reassign to current layout" => "Назначить для текущей раскладки",
        "Refresh HidHide status" => "Обновить состояние HidHide",
        "SDL3 standard" => "Стандарт SDL3",
        "Session hiding affects access by other applications. It requires an active HidHide configuration and a compatible driver. It ends on selection change, disconnect or worker exit." => {
            "Временное скрытие ограничивает доступ других приложений. Нужны активная конфигурация HidHide и совместимый драйвер. Скрытие прекращается при смене устройства, отключении или завершении процесса."
        }
        "Stored raw map belongs to another identity or OS. Reassign for this controller or forget the assignment." => {
            "Раскладка относится к другому устройству или ОС. Назначьте её заново или удалите назначение."
        }
        "System-wide hiding is not available. Physical controllers may also be visible to other applications." => {
            "Системное скрытие недоступно. Другие приложения могут видеть физические контроллеры."
        }
        "Virtual HID vibration is not implemented on macOS yet." => {
            "Вибрация виртуального HID на macOS пока не реализована."
        }
        "Primary disconnected. Its contribution is neutral; virtual devices remain connected." => {
            "Основной контроллер отключён. Его вклад нейтрален. Виртуальные устройства остаются подключёнными."
        }
        "Release buttons, triggers and sticks to resume output." => {
            "Отпустите кнопки, триггеры и стики для возобновления вывода."
        }
        "Unsaved binding edits — open Settings to apply or discard." => {
            "Есть несохранённые биндинги. Откройте настройки для применения или отмены."
        }
        "HIDMaestro driver setup" => "Установка драйвера HIDMaestro",
        "Experimental generic HID output. macOS authorization and game compatibility may be required." => {
            "Экспериментальный виртуальный HID. Требуются разрешения macOS и проверка совместимости."
        }
        "Serial ID" => "Серийный ID",
        "Interface ID" => "ID интерфейса",
        "Session only" => "Только сеанс",
        "Copy device ID" => "Копировать ID устройства",
        "Copy container ID" => "Копировать Container ID",
        "HidHide setup" => "Настройка HidHide",
        "Virtual HID entitlement" => "Разрешение Virtual HID",
        "Session-only controllers require selection in the worker before Enable; reconnect requires selecting the new instance." => {
            "Контроллер с сеансовым ID нужно выбрать в рабочем процессе. После переподключения выберите новый экземпляр."
        }
        "Conflicting stable identities require separate session selections." => {
            "При конфликте стабильных ID выберите отдельные сеансовые экземпляры."
        }
        "Guide unavailable. Choose another cycle button in settings." => {
            "Guide недоступна. Выберите другую кнопку смены режима."
        }
        "Raw layout or transport changed. Reassign before enabling output." => {
            "Раскладка или способ подключения изменились. Назначьте раскладку заново."
        }
        "Raw map preview" => "Предпросмотр раскладки",
        "Reserved hotkey: not forwarded in this mode" => {
            "Горячая клавиша не передаётся в этом режиме"
        }
        "Physical input" => "Физический ввод",
        "This condition uses a reserved hotkey." => {
            "Условие использует зарезервированную горячую клавишу."
        }
        "This chord uses a reserved hotkey. Change the chord or hotkey." => {
            "Комбинация содержит зарезервированную горячую клавишу. Измените комбинацию или клавишу."
        }
        "Hide selected interfaces for this session" => "Скрыть выбранные интерфейсы на сеанс",
        "Release session hiding" => "Снять временное скрытие",
        "Not selected" => "Не выбран",
        "Identity conflict" => "Конфликт ID",
        "Confirm replacement" => "Подтвердить замену",
        "Release controls" => "Отпустите элементы",
        "Ready" => "Готов",
        "Base" => "Базовый",
        "P1 + P2 muted" => "P1 + P2 отключены",
        "Dual · P1 muted" => "Dual · P1 отключён",
        "Dual · P2 muted" => "Dual · P2 отключён",
        "Release margin" => "Гистерезис",
        "Release threshold" => "Порог отпускания",
        "Merged output" => "Итоговый вывод",
        "Condition not met" => "Условие не выполнено",
        "Performance" => "Производительность",
        "Adaptive polling (idle only)" => "Адаптивный опрос в простое",
        "Mouse motion" => "Движение мыши",
        "Cursor" => "Курсор",
        "Raw relative (Windows)" => "Относительный ввод (Windows)",
        "Raw relative input ignores cursor position. Absolute devices are ignored." => {
            "Относительный ввод не зависит от позиции курсора. Абсолютные устройства не учитываются."
        }
        "Choose Cursor or Relative events on macOS." => {
            "На macOS выберите курсор или относительные события."
        }
        "Relative events (macOS)" => "Относительные события (macOS)",
        "Relative events use macOS pointer deltas, not hardware raw counts." => {
            "Относительные события используют смещения указателя macOS, а не сырые отсчёты устройства."
        }
        "Choose Cursor or Raw relative on Windows." => "На Windows выберите курсор или Raw Input.",
        " units/s" => " ед./с",
        "Forward CoreHID feedback (compatible clients only)" => {
            "Передавать обратную связь CoreHID (только совместимые клиенты)"
        }
        "Requires the Portable Joy output report. Standard game rumble is not established." => {
            "Требуется выходной отчёт Portable Joy. Стандартная игровая вибрация не подтверждена."
        }
        "Bindings saved" => "Биндинги сохранены",
        "Bindings applied for this session only" => "Биндинги применены только на этот сеанс",
        "Draft discarded" => "Правки отменены",
        "Profile copied to draft" => "Профиль скопирован в черновик",
        "Configuration loaded into draft; Apply to save" => {
            "Конфигурация загружена в черновик. Нажмите «Применить» для сохранения."
        }
        "Configuration exported" => "Конфигурация экспортирована",
        "Physical vibration request accepted by SDL3" => "SDL3 принял запрос физической вибрации",
        "Select the controller(s) again in this input session, then Enable." => {
            "Выберите контроллеры повторно в этом сеансе, затем включите эмуляцию."
        }
        "Input paused" => "Ввод приостановлен",
        "Excluded devices" => "Исключённые устройства",
        "Session hiding requested for interfaces" => "Запрошено временное скрытие интерфейсов",
        "Preset saved in draft" => "Пресет сохранён в черновике",
        "Preset loaded into draft" => "Пресет загружен в черновик",
        "Preset replaced in draft" => "Пресет заменён в черновике",
        "Preset removed from draft" => "Пресет удалён из черновика",
        "P1" => "P1",
        "P2" => "P2",
        "English" => "English",
        "Русский" => "Русский",
        "Binding navigation" => "Быстрые биндинги",
        "Settings navigation" => "Навигация по настройкам",
        "R3: settings navigation" => "R3: навигация по настройкам",
        "LB/RB or Y/X: previous/next focus · D-pad: adjust · A: activate · B: cancel · R3: bindings" => {
            "LB/RB или Y/X: предыдущий/следующий элемент · D-pad: значение · A: выбрать · B: отмена · R3: биндинги"
        }
        "Apply or discard edits before leaving with the controller." => {
            "Примените или отмените правки перед выходом с геймпада."
        }
        "Routing p95" => "Маршрутизация p95",
        "Loop p95 / p99" => "Цикл p95 / p99",
        "Interval p95" => "Интервал p95",
        "Output p95" => "Вывод p95",
        "Overruns" => "Превышения интервала",
        "Reports/s" => "Отчётов/с",
        "Wired" => "Проводное",
        "Wireless" => "Беспроводное",
        "Unknown" => "Неизвестно",
        "Physical" => "Физическое",
        "Virtual" => "Виртуальное",
        "Unverified" => "Не подтверждено",
        "Axes" => "Оси",
        "Buttons" => "Кнопки",
        "Hats" => "Крестовины",
        "LT digital" => "Цифровой LT",
        "RT digital" => "Цифровой RT",
        "Reserved by Cycle mode. Set Cycle to None or another button to route it." => {
            "Зарезервировано сменой режима. Отключите Cycle или назначьте другую кнопку, чтобы передавать ввод."
        }
        "Legacy Dual profile loaded" => "Профиль Dual загружен",
        "Raw maps" => "Физические раскладки",
        "Pending overlay" => "Ожидающие настройки оверлея",
        "Auto (top right)" => "Авто (сверху справа)",
        "Preview layer" => "Слой предпросмотра",
        "Key" => "Клавиша",
        "Mouse X" => "Мышь X",
        "Mouse Y" => "Мышь Y",
        "Mouse Left" => "Левая кнопка мыши",
        "Mouse Right" => "Правая кнопка мыши",
        "Mouse Middle" => "Средняя кнопка мыши",
        "Mouse Back" => "Кнопка мыши назад",
        "Mouse Forward" => "Кнопка мыши вперёд",
        "Space" => "Пробел",
        "Enter" => "Enter",
        "Tab" => "Tab",
        "Backspace" => "Backspace",
        "LeftShift" => "Левый Shift",
        "RightShift" => "Правый Shift",
        "LeftCtrl" => "Левый Ctrl",
        "RightCtrl" => "Правый Ctrl",
        "LeftAlt" => "Левый Alt",
        "RightAlt" => "Правый Alt",
        "Up" => "Вверх",
        "Down" => "Вниз",
        "Left" => "Влево",
        "Right" => "Вправо",
        " px/s" => " пикс/с",
        " counts/s" => " отсчётов/с",
        "Disable emulation before changing the number of outputs" => {
            "Отключите эмуляцию перед изменением числа выходов."
        }
        "Input engine stopped" => "Рабочий процесс завершился.",
        "Input engine stopped responding. Emulation disabled." => {
            "Рабочий процесс не отвечает. Эмуляция отключена."
        }
        "Worker unavailable" => "Рабочий процесс недоступен.",
        "Worker stopped" => "Рабочий процесс остановлен.",
        "Visibility probe stopped" => "Проверка видимости прервана.",
        "Raw mapping identity or transport changed. Reassign or use SDL3 standard before Apply." => {
            "ID или транспорт раскладки изменились. Назначьте раскладку заново или выберите SDL3 перед применением."
        }
        "Raw mapping transport or identity changed; reassign or use SDL3 standard mapping" => {
            "Транспорт или ID раскладки изменились. Назначьте раскладку заново или выберите SDL3."
        }
        "Raw mapping missing" => "Физическая раскладка отсутствует.",
        "Raw layout changed; reassign or use SDL3 standard mapping" => {
            "Раскладка изменилась. Назначьте её заново или выберите SDL3."
        }
        "Controller disconnected" => "Контроллер отключён.",
        "SDL3 rumble unavailable or rejected" => "Вибрация SDL3 недоступна или отклонена.",
        "Enable outputs, release held controls and configure keyboard or mouse bindings for this mode first" => {
            "Включите выходы, отпустите элементы и настройте клавиатуру или мышь для этого режима."
        }
        "Raw layout changed. Reassign or use SDL3 standard before Apply." => {
            "Раскладка изменилась. Назначьте её заново или выберите SDL3 перед применением."
        }
        _ => s,
    }
}

/// Translate labels at the UI boundary. Source values and stored identifiers remain unchanged.
pub fn source_label(source: joy_core::universal::Source) -> String {
    use joy_core::universal::{Key, Source};
    if !russian() {
        return source.label();
    }
    match source {
        Source::Key(key) => {
            let name = format!("{key:?}");
            let label = if matches!(
                key,
                Key::Digit0
                    | Key::Digit1
                    | Key::Digit2
                    | Key::Digit3
                    | Key::Digit4
                    | Key::Digit5
                    | Key::Digit6
                    | Key::Digit7
                    | Key::Digit8
                    | Key::Digit9
            ) {
                &name[5..]
            } else {
                tr(&name)
            };
            format!("{} {label}", tr("Key"))
        }
        Source::Primary(control) => format!("{} {}", tr("Primary"), control.name()),
        Source::Secondary(control) => format!("{} {}", tr("Secondary"), control.name()),
        _ => tr(&source.label()).to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use joy_core::{
        Control,
        universal::{Key, MouseButton, Source},
    };
    #[test]
    fn locale_changes_display_only() {
        let source = Source::Primary(Control::A);
        let before = serde_json::to_string(&source).unwrap();
        set(false);
        assert_eq!(source_label(source), "Primary A");
        set(true);
        assert_eq!(source_label(source), "Основной A");
        assert_eq!(source_label(Source::Key(Key::Digit3)), "Клавиша 3");
        assert_eq!(
            source_label(Source::MouseButton(MouseButton::Left)),
            "Левая кнопка мыши"
        );
        assert_eq!(tr("HID error 0x1234"), "HID error 0x1234");
        assert_eq!(serde_json::to_string(&source).unwrap(), before);
        set(false);
    }
    #[test]
    fn new_ui_keys_have_a_translation() {
        // The source audit covers direct tr("...") calls. Dynamic values are tested separately.
        set(true);
        for key in [
            "Binding navigation",
            "Settings navigation",
            "Routing p95",
            "Left stick",
            "Raw maps",
            "Pending overlay",
        ] {
            assert_ne!(tr(key), key, "missing translation: {key}");
        }
        set(false);
    }
}
