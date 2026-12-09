use super::{ApiRequest, Method, percent, resolve};

#[test]
fn an_address_carries_its_encoded_pairs() {
    let mut request = ApiRequest::new("r", Method::Get, "https://api.example.com/items");
    request.params = vec![
        ("q".into(), "red shoes".into()),
        ("".into(), "dropped".into()),
        ("page".into(), "2".into()),
    ];
    assert_eq!(
        request.address(),
        "https://api.example.com/items?q=red%20shoes&page=2"
    );
    assert_eq!(percent("café & co"), "caf%C3%A9%20%26%20co");
    request.url = "https://api.example.com/items?sort=new".into();
    request.params.truncate(1);
    assert_eq!(
        request.address(),
        "https://api.example.com/items?sort=new&q=red%20shoes",
        "pairs join a query already there"
    );
}

#[test]
fn variables_fill_in_and_the_missing_are_named() {
    let variables = [("host".into(), "api.example.com".into())];
    assert_eq!(
        resolve("https://{{host}}/v1?key={{ token }}", &variables),
        (
            "https://api.example.com/v1?key={{ token }}".to_string(),
            vec!["token".to_string()]
        )
    );
    assert_eq!(
        resolve("{{host}}/{{open", &variables),
        ("api.example.com/{{open".to_string(), Vec::new()),
        "braces that never close stay as written"
    );
}
