//! A `Client` is `Send`: shared behind a `Mutex`, it can be a team Board's door.

#[test]
fn a_client_is_send() {
    fn send<T: Send>() {}
    send::<risen_learning::Client>();
    send::<std::sync::Mutex<risen_learning::Client>>();
}
