mod catalog;
mod translations;
pub use catalog::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Ru,
    En,
    De,
    Pl,
    Es,
    It,
    Tr,
}

impl Lang {
    pub const ALL: [Self; 7] = [
        Self::En,
        Self::Ru,
        Self::De,
        Self::Pl,
        Self::Es,
        Self::It,
        Self::Tr,
    ];
    pub fn code(self) -> &'static str {
        match self {
            Self::Ru => "ru",
            Self::En => "en",
            Self::De => "de",
            Self::Pl => "pl",
            Self::Es => "es",
            Self::It => "it",
            Self::Tr => "tr",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Ru => "Русский",
            Self::En => "English",
            Self::De => "Deutsch",
            Self::Pl => "Polski",
            Self::Es => "Español",
            Self::It => "Italiano",
            Self::Tr => "Türkçe",
        }
    }
    pub fn parse(locale: &str) -> Option<Self> {
        let code = locale.split(['-', '_', '.']).next()?;
        Self::ALL
            .into_iter()
            .find(|lang| lang.code().eq_ignore_ascii_case(code))
    }
    pub fn system() -> Self {
        sys_locale::get_locale()
            .as_deref()
            .and_then(Self::parse)
            .unwrap_or(Self::En)
    }
    pub fn changed_cells(self, n: usize) -> String {
        self.count(n, true)
    }
    pub fn overrides(self, n: usize) -> String {
        self.count(n, false)
    }
    fn count(self, n: usize, cells: bool) -> String {
        let form = match (n % 10, n % 100) {
            (_, 11..=14) => 2,
            (1, _) if self == Self::Ru || n == 1 => 0,
            (2..=4, _) => 1,
            _ => 2,
        };
        let pair = match (self, cells) {
            (Self::Ru, true) => {
                [[
                    "изменённая клетка",
                    "изменённые клетки",
                    "изменённых клеток",
                ][form]; 2]
            }
            (Self::Ru, false) => [["параметр", "параметра", "параметров"][form]; 2],
            (Self::Pl, true) => [["zmienione pole", "zmienione pola", "zmienionych pól"][form]; 2],
            (Self::Pl, false) => [["nadpisanie", "nadpisania", "nadpisań"][form]; 2],
            (Self::De, true) => ["geändertes Feld", "geänderte Felder"],
            (Self::De, false) => ["eigener Wert", "eigene Werte"],
            (Self::Es, true) => ["casilla modificada", "casillas modificadas"],
            (Self::Es, false) => ["valor propio", "valores propios"],
            (Self::It, true) => ["casella modificata", "caselle modificate"],
            (Self::It, false) => ["valore personalizzato", "valori personalizzati"],
            (Self::Tr, true) => ["değişen hücre"; 2],
            (Self::Tr, false) => ["özel değer"; 2],
            (Self::En, true) => ["changed cell", "changed cells"],
            (Self::En, false) => ["override", "overrides"],
        };
        format!("{n} {}", pair[usize::from(n != 1)])
    }
    pub fn text(self, ru: &'static str, en: &'static str) -> &'static str {
        let idx = match self {
            Self::Ru => return ru,
            Self::En => return en,
            Self::De => 0,
            Self::Pl => 1,
            Self::Es => 2,
            Self::It => 3,
            Self::Tr => 4,
        };
        translations::lookup(en).map_or(en, |values| values[idx])
    }
}
#[test]
fn locales() {
    for l in Lang::ALL {
        assert_eq!(Lang::parse(l.code()), Some(l));
    }
    assert_eq!(Lang::parse("de-DE"), Some(Lang::De));
    assert_eq!(Lang::parse("ES_mx"), Some(Lang::Es));
    assert_eq!(Lang::parse("fr"), None);
    for (n, word) in [
        (1, "nadpisanie"),
        (12, "nadpisań"),
        (21, "nadpisań"),
        (22, "nadpisania"),
    ] {
        assert_eq!(Lang::Pl.overrides(n), format!("{n} {word}"));
    }
}
