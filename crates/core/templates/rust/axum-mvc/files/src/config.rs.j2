use std::env;

pub struct Config {
    pub database_url: String,
    pub host: String,
    pub port: u16,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        Ok(Self {
            database_url: env::var("DATABASE_URL").map_err(|_| "DATABASE_URL is required")?,
            host: env::var("HOST").unwrap_or_else(|_| "127.0.0.1".into()),
            port: match env::var("PORT") {
                Ok(p) => p
                    .parse()
                    .map_err(|_| format!("PORT is not a valid port: {p}"))?,
                Err(_) => 3000,
            },
        })
    }
}
