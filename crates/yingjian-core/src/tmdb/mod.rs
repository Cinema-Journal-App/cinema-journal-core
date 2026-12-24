pub mod card;
pub mod film_info;
pub mod key_check;
pub mod tmdb_client;

pub use film_info::*;
pub use key_check::*;
pub use tmdb_client::*;

fn query(params: &[(&str, &str)]) -> String {
    url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(params)
        .finish()
        .replace('+', "%20")
}
