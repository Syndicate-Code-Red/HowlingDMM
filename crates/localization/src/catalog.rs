use super::Lang;
macro_rules! catalog{
    ($($key:ident => ($ru:literal,$en:literal)),* $(,)?)=>{
        #[derive(Clone,Copy,Debug,Eq,PartialEq,Ord,PartialOrd)]
        pub enum Key{$($key),*}
        pub const RU:&[(Key,&str)]=&[$((Key::$key,$ru)),*];
        pub const EN:&[(Key,&str)]=&[$((Key::$key,$en)),*];
    }
}
catalog! {
    Unmapped=>("Клетка {value} отсутствует в блоках исходной карты. Сохраните через конвертацию.","Cell {value} is outside the original coordinate blocks. Use conversion to save."),
    Syntax=>("Ошибка синтаксиса карты, байт {value}","Map syntax error at byte {value}"),
    Encoding=>("Неверная кодировка UTF-8, байт {value}","Invalid UTF-8 at byte {value}"),
    Exhausted=>("Закончились ключи словаря. Сохраните карту через конвертацию.","Dictionary keys exhausted. Use conversion to save the map."),
    Layout=>("Изменилась структура карты. Прямая запись невозможна.","Map layout changed. Direct write is unavailable."),
    Bounds=>("За границей карты {value}","Outside map bounds {value}"),
    Size=>("Недопустимый размер карты {value}","Invalid map size {value}"),
    Locked=>("Слой заблокирован в клетке {value}","Layer locked at {value}"),
    Stale=>("Карта изменилась. Повторите операцию.","Map changed. Repeat the operation."),
    External=>("Файл изменён извне. Сохраните копию.","File changed externally. Save a copy."),
    Race=>("Конфликт записи. Внешняя версия сохранена в {value}","Save conflict. External version preserved at {value}"),
    Mismatch=>("Не удалось проверить содержимое. Запись отменена.","Verification failed. Save cancelled."),
    Denied=>("Нет доступа к файлу.","Permission denied."),
    LockedFile=>("Файл занят другой программой.","Another application is using the file."),
    Exists=>("Файл уже существует. Выберите новое имя.","File exists. Choose a new name."),
    Full=>("На диске закончилось место.","Insufficient disk space."),
    BadInput=>("Проверьте имя файла, путь и параметры операции.","Check the file name, path and operation settings."),
    BadData=>("Файл повреждён или содержит неподдерживаемые данные.","The file is damaged or contains unsupported data."),
    LargeFile=>("Размер данных превышает допустимый предел.","The data exceeds the size limit."),
    Memory=>("Недостаточно памяти. Уменьшите область операции.","Not enough memory. Choose a smaller region."),
    ReadOnly=>("Файловая система доступна только для чтения.","The file system is read-only."),
    Cancelled=>("Операция прервана.","Operation interrupted."),
    IoCode=>("Системная ошибка ввода-вывода, код {value}.","System I/O error, code {value}."),
    Io=>("Не удалось прочитать или записать данные.","Could not read or write data."),
    MergeSize=>("Для слияния нужны три карты одинакового размера.","All three maps must have the same size for merging."),
    Missing=>("Файл или каталог не найден.","File or directory not found."),
    Background=>("Не удалось выполнить фоновую задачу.","Background task failed."),
    Expression=>("Проверьте имя переменной и выражение DM.","Check the variable name and DM expression."),
    Selection=>("Сначала выделите область.","Select a region first."),
}
impl Lang {
    pub fn message(self, key: Key) -> &'static str {
        self.text(RU[key as usize].1, EN[key as usize].1)
    }
    pub fn format(self, key: Key, value: impl std::fmt::Display) -> String {
        self.message(key).replace("{value}", &value.to_string())
    }
}
#[test]
fn matching_keys_and_parameters() {
    use std::collections::BTreeMap;
    let signature = |rows: &[(Key, &str)]| {
        rows.iter()
            .map(|(k, text)| {
                assert!(!text.trim().is_empty());
                let mut params = text
                    .split('{')
                    .skip(1)
                    .map(|p| p.split_once('}').unwrap().0.to_owned())
                    .collect::<Vec<_>>();
                params.sort();
                (*k, params)
            })
            .collect::<BTreeMap<_, _>>()
    };
    for lang in Lang::ALL {
        let messages = EN
            .iter()
            .map(|(key, _)| (*key, lang.message(*key)))
            .collect::<Vec<_>>();
        assert_eq!(signature(&messages), signature(EN));
    }
    for n in [0, 1, 2, 4, 5, 11, 12, 14, 21, 22, 101, 111] {
        assert!(Lang::Ru.overrides(n).ends_with(match n {
            1 | 21 | 101 => "параметр",
            2 | 4 | 22 => "параметра",
            _ => "параметров",
        }));
        assert!(
            Lang::En
                .changed_cells(n)
                .ends_with(if n == 1 { "cell" } else { "cells" })
        );
    }
}
