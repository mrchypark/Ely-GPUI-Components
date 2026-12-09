use super::*;

#[test]
fn numbers_show_the_places_their_value_and_step_need() {
    assert_eq!(places(0.5, 0.1), 1);
    assert_eq!(places(14.0, 1.0), 0);
    assert_eq!(places(0.25, 0.05), 2);
    assert_eq!(places(0.0, 0.5), 1);
}

#[test]
fn json_holds_only_what_changed() {
    let groups = vec![(
        SharedString::from("Editor"),
        vec![
            Setting {
                key: "editor.fontSize".into(),
                title: "Font size".into(),
                description: "".into(),
                value: SettingValue::Number {
                    value: 15.0,
                    min: 8.0,
                    max: 32.0,
                    step: 1.0,
                },
                default: SettingValue::Number {
                    value: 14.0,
                    min: 8.0,
                    max: 32.0,
                    step: 1.0,
                },
            },
            Setting {
                key: "editor.minimap".into(),
                title: "Minimap".into(),
                description: "".into(),
                value: SettingValue::Bool(true),
                default: SettingValue::Bool(true),
            },
        ],
    )];
    let json: serde_json::Value = serde_json::from_str(&settings_json(&groups)).expect("json");
    assert_eq!(json, serde_json::json!({ "editor.fontSize": 15.0 }));
}
