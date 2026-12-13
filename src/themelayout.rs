//! A GtkLayoutManager that hands allocation to a closure, so modules can be
//! positioned from the theme's rectangles at whatever size the window gets.

use gtk::glib;
use gtk::subclass::prelude::*;
use std::cell::{Cell, RefCell};

type AllocFn = Box<dyn Fn(&gtk::Widget, i32, i32)>;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct ThemeLayout {
        pub natural: Cell<(i32, i32)>,
        pub allocate: RefCell<Option<AllocFn>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ThemeLayout {
        const NAME: &'static str = "GimploginThemeLayout";
        type Type = super::ThemeLayout;
        type ParentType = gtk::LayoutManager;
    }

    impl ObjectImpl for ThemeLayout {}

    impl LayoutManagerImpl for ThemeLayout {
        fn measure(
            &self,
            _: &gtk::Widget,
            orientation: gtk::Orientation,
            _: i32,
        ) -> (i32, i32, i32, i32) {
            let (w, h) = self.natural.get();
            // minimum 0: the window may be any size, the theme scales to it
            (
                0,
                if orientation == gtk::Orientation::Horizontal {
                    w
                } else {
                    h
                },
                -1,
                -1,
            )
        }

        fn allocate(&self, widget: &gtk::Widget, width: i32, height: i32, _: i32) {
            if let Some(f) = self.allocate.borrow().as_ref() {
                f(widget, width, height);
            }
        }
    }
}

glib::wrapper! {
    pub struct ThemeLayout(ObjectSubclass<imp::ThemeLayout>) @extends gtk::LayoutManager;
}

impl ThemeLayout {
    pub fn new(natural: (i32, i32), allocate: impl Fn(&gtk::Widget, i32, i32) + 'static) -> Self {
        let obj: Self = glib::Object::new();
        obj.imp().natural.set(natural);
        *obj.imp().allocate.borrow_mut() = Some(Box::new(allocate));
        obj
    }
}
