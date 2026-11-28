//! Value ranges and display formatting.
//!
//! This is the single implementation of the formatting rules the C code
//! duplicates in `gui.c` (`custom_value_output_cb`) and `preset_xml.c`
//! (`format_value`). Both differ slightly: the GUI uses the `.decimal` field
//! and separates a suffix with a space, while the XML writer always prints two
//! decimals and appends the suffix directly. [`ValueSpec::format_display`] and
//! [`ValueSpec::format_xml`] preserve each behaviour on top of shared logic.

use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    /// Print the numeric value.
    Plain,
    /// Print a label from the label list (indexed by `value - min`).
    Label,
    /// Print the packed position/ID number as-is.
    PackedPosId,
    /// Print nothing.
    None,
}

impl Display {
    fn from_name(name: &str) -> Self {
        match name {
            "label" => Self::Label,
            "posid" => Self::PackedPosId,
            "none" => Self::None,
            _ => Self::Plain,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ValueSpec {
    pub min: f64,
    pub max: f64,
    pub display: Display,
    pub labels: Vec<String>,
    pub offset: f64,
    pub step: f64,
    /// Number of decimal places when the C `VALUE_TYPE_DECIMAL` flag was set.
    pub decimals: Option<u8>,
    pub suffix: Option<String>,
    /// Additional range used when the value lies outside `min..=max`.
    pub extra: Option<Arc<ValueSpec>>,
}

impl ValueSpec {
    pub fn new(min: f64, max: f64, display: Display) -> Self {
        Self {
            min,
            max,
            display,
            labels: Vec::new(),
            offset: 0.0,
            step: 1.0,
            decimals: None,
            suffix: None,
            extra: None,
        }
    }

    /// Fallback spec for parameters only known from the XML/modifier tables.
    pub fn plain_default() -> Self {
        Self::new(0.0, 0.0, Display::Plain)
    }

    pub fn from_raw(raw: &crate::raw::RawValueSpec) -> Self {
        Self {
            min: raw.min,
            max: raw.max,
            display: Display::from_name(&raw.display),
            labels: raw.labels.clone(),
            offset: raw.offset,
            step: raw.step,
            decimals: raw.decimal,
            suffix: raw.suffix.clone().filter(|suffix| !suffix.is_empty()),
            extra: None,
        }
    }

    /// Follow the `extra` chain while `value` is outside the current range.
    pub fn effective(&self, value: u32) -> &Self {
        let mut current = self;
        while let Some(extra) = &current.extra {
            let numeric = value as f64;
            if numeric >= current.min && numeric <= current.max {
                break;
            }
            current = extra;
        }
        current
    }

    pub fn label(&self, value: u32) -> Option<&str> {
        let index = value as i64 - self.min.round() as i64;
        if index < 0 {
            return None;
        }
        self.labels.get(index as usize).map(String::as_str)
    }

    /// Format for the GUI: uses the `.decimal` field and a space before the suffix.
    /// Decimals come from the effective spec so extra ranges format correctly.
    pub fn format_display(&self, value: u32) -> String {
        let effective = self.effective(value);
        effective.format_with(value, effective.decimals, true)
    }

    /// Format for preset XML, matching `preset_xml.c`: two decimals when the
    /// value is decimal and no space before the suffix.
    pub fn format_xml(&self, value: u32) -> String {
        let effective = self.effective(value);
        effective.format_with(value, effective.decimals.map(|_| 2), false)
    }

    fn format_with(&self, value: u32, decimals: Option<u8>, suffix_space: bool) -> String {
        let effective = self.effective(value);
        match effective.display {
            Display::None => String::new(),
            Display::PackedPosId => value.to_string(),
            Display::Label => {
                if let Some(label) = effective.label(value) {
                    return label.to_string();
                }
                // Labels may live in the XML metadata instead; fall back to a number.
                value.to_string()
            }
            Display::Plain => {
                let scaled = (value as f64 + effective.offset) * effective.step;
                let text = match decimals {
                    Some(places) => {
                        let places = places as usize;
                        format!("{scaled:.places$}")
                    }
                    None => format!("{}", scaled as i64),
                };
                match &effective.suffix {
                    Some(suffix) if suffix_space => format!("{text} {suffix}"),
                    Some(suffix) => format!("{text}{suffix}"),
                    None => text,
                }
            }
        }
    }

    /// True when `value` is outside the primary range but covered by `extra`.
    pub fn is_extra(&self, value: u32) -> bool {
        let numeric = value as f64;
        (numeric < self.min || numeric > self.max) && self.extra.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label_spec() -> ValueSpec {
        ValueSpec {
            min: 0.0,
            max: 1.0,
            display: Display::Label,
            labels: vec!["Off".into(), "On".into()],
            ..ValueSpec::new(0.0, 1.0, Display::Label)
        }
    }

    #[test]
    fn labels_are_indexed_from_min() {
        let mut spec = label_spec();
        spec.min = 129.0;
        spec.max = 131.0;
        spec.labels = vec!["Cry".into(), "Full".into(), "Clyde".into()];
        assert_eq!(spec.format_display(129), "Cry");
        assert_eq!(spec.format_display(131), "Clyde");
        assert_eq!(spec.format_xml(130), "Full");
    }

    #[test]
    fn offset_step_and_suffix_differ_between_views() {
        let spec = ValueSpec {
            min: 0.0,
            max: 94.0,
            display: Display::Plain,
            offset: 5.0,
            step: 0.01,
            decimals: Some(2),
            suffix: Some("Hz".into()),
            ..ValueSpec::new(0.0, 94.0, Display::Plain)
        };
        assert_eq!(spec.format_display(0), "0.05 Hz");
        assert_eq!(spec.format_xml(0), "0.05Hz");
    }

    #[test]
    fn extra_ranges_take_over_outside_the_primary_range() {
        let extra = ValueSpec {
            min: 95.0,
            max: 185.0,
            offset: -85.0,
            step: 0.1,
            decimals: Some(1),
            suffix: Some("Hz".into()),
            ..ValueSpec::new(95.0, 185.0, Display::Plain)
        };
        let spec = ValueSpec {
            min: 0.0,
            max: 94.0,
            extra: Some(Arc::new(extra)),
            ..ValueSpec::new(0.0, 94.0, Display::Plain)
        };
        assert_eq!(spec.format_display(100), "1.5 Hz");
        assert_eq!(spec.format_display(94), "94");
        assert!(spec.is_extra(100));
        assert!(!spec.is_extra(94));
    }

    #[test]
    fn none_and_posid_print_as_expected() {
        let none = ValueSpec::new(0.0, 0.0, Display::None);
        assert_eq!(none.format_display(5), "");
        let posid = ValueSpec::new(0.0, 0.0, Display::PackedPosId);
        assert_eq!(posid.format_xml(854594), "854594");
    }
}
