use super::*;

#[derive(Clone, Debug, PartialEq)]
pub enum SettingValue {
    Bool(bool),
    Text {
        value: SharedString,
        required: bool,
    },
    Number {
        value: f64,
        min: f64,
        max: f64,
        step: f64,
    },
    Choice {
        value: SharedString,
        choices: Vec<SharedString>,
    },
}

impl SettingValue {
    pub fn json(&self) -> serde_json::Value {
        match self {
            SettingValue::Bool(on) => (*on).into(),
            SettingValue::Text { value, .. } => value.to_string().into(),
            SettingValue::Number { value, .. } => serde_json::Number::from_f64(*value)
                .map(serde_json::Value::Number)
                .expect("a setting's number is finite"),
            SettingValue::Choice { value, .. } => value.to_string().into(),
        }
    }
}

/// One setting: its dotted key, title, what it does, its value and the value it starts from.
#[derive(Clone, Debug, PartialEq)]
pub struct Setting {
    pub key: SharedString,
    pub title: SharedString,
    pub description: SharedString,
    pub value: SettingValue,
    pub default: SettingValue,
}

impl Setting {
    pub fn modified(&self) -> bool {
        self.value != self.default
    }
}

/// The settings changed from their defaults, as a settings file holds them.
pub fn settings_json(groups: &[(SharedString, Vec<Setting>)]) -> String {
    let map: serde_json::Map<String, serde_json::Value> = groups
        .iter()
        .flat_map(|(_, settings)| settings)
        .filter(|setting| setting.modified())
        .map(|setting| (setting.key.to_string(), setting.value.json()))
        .collect();
    serde_json::to_string_pretty(&serde_json::Value::Object(map)).expect("settings serialize")
}

pub(super) type OnChange = Rc<dyn Fn(&SharedString, SettingValue, &mut Window, &mut App)>;
pub(super) type OnIndex = Rc<dyn Fn(usize, &mut Window, &mut App)>;
pub(super) type OnFlag = Rc<dyn Fn(bool, &mut Window, &mut App)>;
