use serde::Deserialize;
use std::{error::Error, fmt, str::FromStr};

#[derive(Debug, Deserialize)]
pub struct Config {
    pub system_settings: SystemSettings,
    pub todo_settings: TodoSettings,
}

#[derive(Debug, Deserialize)]
pub struct SystemSettings {
    pub os: String,
}

impl Config {
    pub fn check_config(&self) -> Result<(), Box<dyn Error>> {
        self.system_settings.os.parse::<Os>()?;

        Ok(())
    }
}

#[derive(Debug, Deserialize)]
pub struct TodoSettings {
    pub history_len: usize,
}

pub enum Os {
    Mac,
    Linux,
}

#[derive(Debug)]
pub struct OsParseError {
    pub input: String,
}

impl Error for OsParseError {}

impl fmt::Display for OsParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} is not a valid os for ratop", self.input)
    }
}

impl FromStr for Os {
    type Err = OsParseError;

    fn from_str(os: &str) -> Result<Self, OsParseError> {
        match os {
            "mac" => Ok(Os::Mac),
            "linux" => Ok(Os::Linux),
            other => Err(OsParseError {
                input: other.to_string(), // need to update this to fmt version later
            }),
        }
    }
}
