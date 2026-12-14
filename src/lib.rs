pub mod mount;
pub mod profiles;
pub mod ssh;
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
