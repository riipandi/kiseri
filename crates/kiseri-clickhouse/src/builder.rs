//! The builder that turns a connection string and a few settings into a [`ClickhouseDriver`].

use std::collections::BTreeMap;
use std::fmt;

use clickhouse::Client;
use kiseri::Result;
use tokio::runtime::Handle;

use crate::config;
use crate::driver::ClickhouseDriver;
use crate::error::invalid;

/// The setting that makes the server send a `JSON` column as its text.
const JSON_AS_TEXT: &str = "output_format_binary_write_json_as_string";

/// The settings sent with each request, unless they are turned off.
const DEFAULT_SETTINGS: [(&str, &str); 6] = [
    // An outer join gives null for a missing row, not the default of the column's type.
    ("join_use_nulls", "1"),
    // A null in a column that is not nullable is an error, not the column's default. The first is
    // for rows sent as data, the second for `insert .. select`.
    ("input_format_null_as_default", "0"),
    ("insert_null_as_default", "0"),
    // A cast of a null is null, not an error.
    ("cast_keep_nullable", "1"),
    // An `alter table .. update` returns when the change is applied.
    ("mutations_sync", "1"),
    (JSON_AS_TEXT, "1"),
];

/// What a request says about itself, which the driver writes: the statement, the login, and the
/// format it reads.
const RESERVED: [&str; 9] = [
    "query",
    "query_id",
    "database",
    "user",
    "password",
    "default_format",
    "compress",
    "decompress",
    "role",
];

/// Builds a [`ClickhouseDriver`]: the ClickHouse settings sent with each request. Get one from
/// [`ClickhouseDriver::builder`].
///
/// These settings are sent by default, because without them ClickHouse stores or returns another
/// value than the query says, with no error, or answers before a change is applied:
/// `join_use_nulls = 1`, `input_format_null_as_default = 0`, `insert_null_as_default = 0`,
/// `cast_keep_nullable = 1`, `mutations_sync = 1`, and
/// `output_format_binary_write_json_as_string = 1`, which the driver needs to read a `JSON` column.
///
/// Since v0.9.0.
#[must_use]
pub struct ClickhouseDriverBuilder {
    url: String,
    settings: BTreeMap<String, String>,
    default_settings: bool,
}

// Not derived: the connection string can hold a password, which the printout must not show.
impl fmt::Debug for ClickhouseDriverBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClickhouseDriverBuilder")
            .field("settings", &self.settings.keys())
            .field("default_settings", &self.default_settings)
            .finish_non_exhaustive()
    }
}

impl ClickhouseDriverBuilder {
    pub(crate) fn new(url: &str) -> Self {
        Self {
            url: url.to_owned(),
            settings: BTreeMap::new(),
            default_settings: true,
        }
    }

    /// Sends the ClickHouse setting `name` with each request, such as `max_execution_time`. It
    /// replaces a default setting of the same name.
    ///
    /// Since v0.9.0.
    pub fn setting(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.settings.insert(name.into(), value.into());
        self
    }

    /// Whether the default settings are sent; the default is `true`. The server refuses every
    /// setting of a user whose profile has `readonly = 1` (code 164), so such a user needs `false`.
    /// An outer join then gives the default of a column's type for a missing row, and a `JSON`
    /// column has to be cast to `String` to be read.
    ///
    /// Since v0.9.0.
    pub fn default_settings(mut self, send: bool) -> Self {
        self.default_settings = send;
        self
    }

    /// Builds the driver. Nothing is sent yet, so a wrong host or password fails the first query,
    /// not this call.
    ///
    /// # Errors
    ///
    /// [`Error::Driver`](kiseri::Error::Driver) when the connection string does not parse, no tokio
    /// runtime is running, or [`setting`](Self::setting) names what the driver sends itself (the
    /// query and its id, the login, the format, or a `param_` parameter).
    ///
    /// Since v0.9.0.
    pub fn build(self) -> Result<ClickhouseDriver> {
        let target = config::parse(&self.url).map_err(invalid)?;
        let handle = Handle::try_current()
            .map_err(|_| invalid("no tokio runtime: build the ClickHouse driver inside one, and use it there"))?;
        if let Some(name) = self
            .settings
            .keys()
            .find(|name| RESERVED.contains(&name.as_str()) || name.starts_with("param_"))
        {
            return Err(invalid(format!("`{name}` is not a setting: the driver sends it itself")));
        }
        let mut settings = self.settings;
        if self.default_settings {
            for (name, value) in DEFAULT_SETTINGS {
                settings.entry(name.to_owned()).or_insert_with(|| value.to_owned());
            }
        }
        let json_as_text = settings.get(JSON_AS_TEXT).is_some_and(|value| value == "1");

        let mut client = Client::default().with_url(target.address);
        if let Some(user) = target.user {
            client = client.with_user(user);
        }
        if let Some(password) = target.password {
            client = client.with_password(password);
        }
        if let Some(database) = target.database {
            client = client.with_database(database);
        }
        for (name, value) in settings {
            client = client.with_setting(name, value);
        }
        Ok(ClickhouseDriver::with_client(client, handle, json_as_text))
    }
}

#[cfg(test)]
mod tests {
    use kiseri::Error;

    use super::*;

    const URL: &str = "clickhouse://hermione:crookshanks@db.example.com/hogwarts";

    fn message(result: Result<ClickhouseDriver>) -> String {
        match result.unwrap_err() {
            Error::Driver(error) => error.to_string(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_driver_outside_a_runtime_is_an_error_not_a_panic() {
        assert!(message(ClickhouseDriver::builder(URL).build()).contains("no tokio runtime"));
    }

    #[tokio::test]
    async fn debug_leaves_out_the_connection_string_and_the_values() {
        let builder = ClickhouseDriver::builder(URL).setting("s3_secret", "alohomora");
        let shown = format!("{builder:?} {:?}", builder_driver());
        for secret in ["crookshanks", "hermione", "alohomora"] {
            assert!(!shown.contains(secret), "{shown}");
        }
    }

    fn builder_driver() -> ClickhouseDriver {
        ClickhouseDriver::connect(URL).unwrap()
    }

    #[tokio::test]
    async fn what_the_driver_sends_itself_is_not_a_setting() {
        for name in ["query_id", "password", "default_format", "param_p1"] {
            let error = message(ClickhouseDriver::builder(URL).setting(name, "crookshanks").build());
            assert!(error.contains(name) && !error.contains("crookshanks"), "{error}");
        }
    }
}
