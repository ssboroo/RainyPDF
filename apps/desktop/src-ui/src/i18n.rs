#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Mn,
    En,
}

impl Lang {
    pub const ALL: &'static [Lang] = &[Lang::Mn, Lang::En];

    pub fn code(self) -> &'static str {
        match self {
            Lang::Mn => "mn",
            Lang::En => "en",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Lang::Mn => "MN · Монгол",
            Lang::En => "EN · English",
        }
    }

    pub fn from_code(code: &str) -> Self {
        if code == "en" { Lang::En } else { Lang::Mn }
    }

    pub fn hero_heading(self) -> &'static str {
        match self {
            Lang::Mn => "Өнөөдөр ямар ажил хийх вэ?",
            Lang::En => "What would you like to work on today?",
        }
    }

    pub fn all_tools(self) -> &'static str {
        match self {
            Lang::Mn => "Бүх хэрэгсэл",
            Lang::En => "All tools",
        }
    }

    pub fn work_across_files(self) -> &'static str {
        match self {
            Lang::Mn => "Олон файлтай ажиллах",
            Lang::En => "Work across files",
        }
    }

    pub fn open_file(self) -> &'static str {
        match self {
            Lang::Mn => "Файл нээх",
            Lang::En => "Open file",
        }
    }

    pub fn suggested_tools(self) -> &'static str {
        match self {
            Lang::Mn => "Санал болгох хэрэгслүүд",
            Lang::En => "Suggested tools",
        }
    }

    pub fn recent_files(self) -> &'static str {
        match self {
            Lang::Mn => "Сүүлийн файлууд",
            Lang::En => "Recent files",
        }
    }

    pub fn create_template(self) -> &'static str {
        match self {
            Lang::Mn => "Загвараас үүсгэх",
            Lang::En => "Create from a template",
        }
    }

    pub fn command_palette_placeholder(self) -> &'static str {
        match self {
            Lang::Mn => "Команд эсвэл хэрэгсэл хайх…",
            Lang::En => "Type a command or tool (e.g. export, preflight, organize, dark)...",
        }
    }
}
