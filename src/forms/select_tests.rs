use super::*;

#[test]
fn select_disabled_accessibility_node_is_marked_disabled() {
    let select = A11yDisabled::new(div().id("select").role(Role::ComboBox));
    let mut node = gpui::accesskit::Node::new(Role::ComboBox);
    select.write_a11y_info(&mut node);
    assert!(node.is_disabled());
}
