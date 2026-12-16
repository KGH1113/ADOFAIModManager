//! GPUI 0.2 has no accessibility node for a text element. Expose the full
//! value to AppKit without adding a view that would intercept pointer events.
use gpui::{Bounds, Pixels, Window};
use objc2::rc::{Retained, Weak};
use objc2_app_kit::{
    NSAccessibility, NSAccessibilityElement, NSAccessibilityStaticTextRole, NSView,
};
use objc2_foundation::{NSArray, NSMutableArray, NSPoint, NSRect, NSSize, NSString};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

pub(super) struct Label {
    parent: Weak<NSView>,
    node: Retained<NSAccessibilityElement>,
}

impl Label {
    pub fn new(window: &Window) -> Option<Self> {
        let handle = HasWindowHandle::window_handle(window).ok()?;
        let RawWindowHandle::AppKit(view) = handle.as_raw() else {
            return None;
        };
        // SAFETY: GPUI owns the NSView for this window borrow on the main thread.
        let parent = unsafe { view.ns_view.cast::<NSView>().as_ref() };
        let node = NSAccessibilityElement::new();
        node.setAccessibilityElement(true);
        let children = parent.accessibilityChildren().unwrap_or_else(NSArray::new);
        // SAFETY: The parent is the owning NSView and its other AX children are preserved.
        unsafe {
            node.setAccessibilityRole(Some(NSAccessibilityStaticTextRole));
            node.setAccessibilityParent(Some(parent));
            parent.setAccessibilityChildren(Some(&children.arrayByAddingObject(&node)));
        }
        Some(Self {
            parent: Weak::new(parent),
            node,
        })
    }

    pub fn update(&self, bounds: Bounds<Pixels>, text: &str) {
        let Some(view) = self.parent.load() else {
            return;
        };
        let mut y = f64::from(bounds.origin.y);
        let height = f64::from(bounds.size.height);
        if !view.isFlipped() {
            y = view.bounds().size.height - y - height;
        }
        self.node.setAccessibilityFrameInParentSpace(NSRect::new(
            NSPoint::new(f64::from(bounds.origin.x), y),
            NSSize::new(f64::from(bounds.size.width), height),
        ));
        // SAFETY: AXStaticText expects an NSString as its value.
        unsafe {
            self.node
                .setAccessibilityValue(Some(&NSString::from_str(text)))
        }
    }
}

impl Drop for Label {
    fn drop(&mut self) {
        if let Some(view) = self.parent.load()
            && let Some(children) = view.accessibilityChildren()
        {
            let remaining = NSMutableArray::new();
            remaining.addObjectsFromArray(&children);
            remaining.removeObjectIdenticalTo(&self.node);
            // SAFETY: Only this label was removed from the view's AX children.
            unsafe { view.setAccessibilityChildren((remaining.count() != 0).then_some(&remaining)) }
        }
    }
}
