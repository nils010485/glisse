use gtk::subclass::prelude::*;

use super::*;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Disclosure {
        pub(super) topic: std::cell::OnceCell<(String, Tip)>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Disclosure {
        const NAME: &'static str = "GlisseDisclosure";
        type Type = super::Disclosure;
        type ParentType = Button;
    }

    impl ObjectImpl for Disclosure {}
    impl WidgetImpl for Disclosure {}
    impl ButtonImpl for Disclosure {}
}

glib::wrapper! {
    pub struct Disclosure(ObjectSubclass<imp::Disclosure>)
        @extends Button, gtk::Widget,
        @implements gtk::Accessible, gtk::Actionable, gtk::Buildable, gtk::ConstraintTarget;
}

pub(super) fn button(title: &str, tip: Tip) -> Button {
    let button: Disclosure = glib::Object::new();
    button.imp().topic.get_or_init(|| (title.to_owned(), tip));
    button.upcast()
}

// Read the page at open time: some settings appear only for a particular device or mode.
pub(in crate::ui) fn topics(root: &gtk::Widget) -> Vec<(String, Tip)> {
    fn visit(parent: &gtk::Widget, topics: &mut Vec<(String, Tip)>) {
        let mut child = parent.first_child();
        while let Some(widget) = child {
            child = widget.next_sibling();
            if !widget.is_visible() || !widget.is_child_visible() {
                continue;
            }
            if let Some(disclosure) = widget.downcast_ref::<Disclosure>() {
                let (name, tip) = disclosure.imp().topic.get().unwrap();
                let title = match tip.guide {
                    Guide::Title(title) => tr(title),
                    Guide::Bindings => tr("Affectations"),
                    _ => name,
                };
                if !topics.iter().any(|(label, _)| label == title) {
                    topics.push((title.to_owned(), *tip));
                }
            } else {
                visit(&widget, topics);
            }
        }
    }
    let mut topics = Vec::new();
    visit(root, &mut topics);
    topics
}
