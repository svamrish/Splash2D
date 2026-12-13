use std::str::FromStr;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum ShapeType {
    Rectangle = 0,
    Ellipse = 1,
    Line = 2,
    Arc = 4,
    Image = 5,
    Text = 7,
    Sprite = 8,
    Path = 9,
}

impl std::fmt::Display for ShapeType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ShapeType::Rectangle => write!(f, "Rectangle"),
            ShapeType::Ellipse => write!(f, "Ellipse"),
            ShapeType::Line => write!(f, "Line"),
            ShapeType::Arc => write!(f, "Arc"),
            ShapeType::Image => write!(f, "Image"),
            ShapeType::Text => write!(f, "Text"),
            ShapeType::Sprite => write!(f, "Sprite"),
            ShapeType::Path => write!(f, "Path"),
        }
    }
}

impl FromStr for ShapeType {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_lowercase().as_str() {
            "rectangle" => Ok(ShapeType::Rectangle),
            "ellipse" => Ok(ShapeType::Ellipse),
            "line" => Ok(ShapeType::Line),
            "arc" => Ok(ShapeType::Arc),
            "image" => Ok(ShapeType::Image),
            "text" => Ok(ShapeType::Text),
            "sprite" => Ok(ShapeType::Sprite),
            "path" => Ok(ShapeType::Path),
            _ => Err(()),
        }
    }
}

// Helper functions for converting between string and ShapeType
/// Parse a string into the canonical shape type name. Returns "Unknown" if parsing fails.
pub fn normalize_shape_type(input: &str) -> String {
    match ShapeType::from_str(input) {
        Ok(st) => st.to_string(),
        Err(_) => String::from("Unknown"),
    }
}

/// Return true if the provided string maps to a valid ShapeType.
pub fn is_valid_shape_type(input: &str) -> bool {
    ShapeType::from_str(input).is_ok()
}
