use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gender {
    Male,
    Female,
}

impl Gender {
    pub fn label_th(&self) -> &'static str {
        match self {
            Gender::Male => "ชาย",
            Gender::Female => "หญิง",
        }
    }

    pub fn as_db_str(&self) -> &'static str {
        match self {
            Gender::Male => "male",
            Gender::Female => "female",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        if s.eq_ignore_ascii_case("male") {
            Gender::Male
        } else {
            Gender::Female
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityLevel {
    Sedentary,
    Light,
    Moderate,
    Active,
    VeryActive,
}

impl ActivityLevel {
    pub fn multiplier(&self) -> f64 {
        match self {
            ActivityLevel::Sedentary => 1.2,
            ActivityLevel::Light => 1.375,
            ActivityLevel::Moderate => 1.55,
            ActivityLevel::Active => 1.725,
            ActivityLevel::VeryActive => 1.9,
        }
    }

    pub fn label_th(&self) -> &'static str {
        match self {
            ActivityLevel::Sedentary => "นั่งทำงานอยู่กับที่ (แทบไม่ออกกำลังกาย)",
            ActivityLevel::Light => "ขยับตัวเบาๆ / ออกกำลังกาย 1–2 วันต่อสัปดาห์",
            ActivityLevel::Moderate => "ออกกำลังกายปานกลาง 3–5 วันต่อสัปดาห์",
            ActivityLevel::Active => "ออกกำลังกายสม่ำเสมอ 6–7 วันต่อสัปดาห์",
            ActivityLevel::VeryActive => "ใช้แรงกายหนักมาก หรือซ้อมกีฬาเช้า-เย็น",
        }
    }

    pub fn as_db_str(&self) -> &'static str {
        match self {
            ActivityLevel::Sedentary => "sedentary",
            ActivityLevel::Light => "light",
            ActivityLevel::Moderate => "moderate",
            ActivityLevel::Active => "active",
            ActivityLevel::VeryActive => "very_active",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "sedentary" => ActivityLevel::Sedentary,
            "light" => ActivityLevel::Light,
            "active" => ActivityLevel::Active,
            "very_active" => ActivityLevel::VeryActive,
            _ => ActivityLevel::Moderate,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaceGoal {
    Gentle,
    Balanced,
    Focused,
}

impl PaceGoal {
    pub fn deficit_kcal(&self) -> i32 {
        match self {
            PaceGoal::Gentle => 300,
            PaceGoal::Balanced => 500,
            PaceGoal::Focused => 650,
        }
    }

    pub fn label_th(&self) -> &'static str {
        match self {
            PaceGoal::Gentle => "ค่อยเป็นค่อยไป (~0.3 กก./สัปดาห์ • สบาย ไม่โหย)",
            PaceGoal::Balanced => "สมดุลมาตรฐาน (~0.5 กก./สัปดาห์ • แนะนำโดยนักกำหนดอาหาร)",
            PaceGoal::Focused => "จริงจังแต่ปลอดภัย (~0.65 กก./สัปดาห์ • เน้นโปรตีนสูง)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IfProtocol {
    #[serde(rename = "16:8")]
    If16_8,
    #[serde(rename = "14:10")]
    If14_10,
    #[serde(rename = "18:6")]
    If18_6,
    #[serde(rename = "12:12")]
    If12_12,
}

impl IfProtocol {
    pub fn fast_hours(&self) -> f64 {
        match self {
            IfProtocol::If16_8 => 16.0,
            IfProtocol::If14_10 => 14.0,
            IfProtocol::If18_6 => 18.0,
            IfProtocol::If12_12 => 12.0,
        }
    }

    pub fn eat_hours(&self) -> f64 {
        24.0 - self.fast_hours()
    }

    pub fn code(&self) -> &'static str {
        match self {
            IfProtocol::If16_8 => "16:8",
            IfProtocol::If14_10 => "14:10",
            IfProtocol::If18_6 => "18:6",
            IfProtocol::If12_12 => "12:12",
        }
    }

    pub fn label_th(&self) -> &'static str {
        match self {
            IfProtocol::If16_8 => "สูตร 16:8 (พักท้อง 16 ชม. • ทาน 8 ชม. ยอดนิยม)",
            IfProtocol::If14_10 => "สูตร 14:10 (พักท้อง 14 ชม. • ทาน 10 ชม. เหมาะกับมือใหม่)",
            IfProtocol::If18_6 => "สูตร 18:6 (พักท้อง 18 ชม. • ทาน 6 ชม.)",
            IfProtocol::If12_12 => "สูตร 12:12 (พักท้องตามเวลาหลับ 12 ชม. • สมดุลธรรมชาติ)",
        }
    }

    pub fn from_code(s: &str) -> Self {
        match s {
            "14:10" => IfProtocol::If14_10,
            "18:6" => IfProtocol::If18_6,
            "12:12" => IfProtocol::If12_12,
            _ => IfProtocol::If16_8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MealSlot {
    Breakfast,
    Lunch,
    Dinner,
    Snack,
}

impl MealSlot {
    pub fn label_th(&self) -> &'static str {
        match self {
            MealSlot::Breakfast => "มื้อเช้า",
            MealSlot::Lunch => "มื้อกลางวัน",
            MealSlot::Dinner => "มื้อเย็น",
            MealSlot::Snack => "มื้อว่าง / เครื่องดื่ม",
        }
    }

    pub fn as_db_str(&self) -> &'static str {
        match self {
            MealSlot::Breakfast => "breakfast",
            MealSlot::Lunch => "lunch",
            MealSlot::Dinner => "dinner",
            MealSlot::Snack => "snack",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "breakfast" => MealSlot::Breakfast,
            "lunch" => MealSlot::Lunch,
            "dinner" => MealSlot::Dinner,
            _ => MealSlot::Snack,
        }
    }

    pub fn all() -> [MealSlot; 4] {
        [
            MealSlot::Breakfast,
            MealSlot::Lunch,
            MealSlot::Dinner,
            MealSlot::Snack,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlateGroup {
    Vegetable,
    Carb,
    Protein,
    Mixed,
    DrinkOrSweet,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UserProfile {
    pub display_name: String,
    pub gender: Gender,
    pub age_years: u8,
    pub height_cm: f64,
    pub start_weight_kg: f64,
    pub current_weight_kg: f64,
    pub target_weight_kg: f64,
    pub waist_cm: Option<f64>,
    pub activity_level: ActivityLevel,
    pub pace_goal: PaceGoal,
    pub daily_calorie_target: i32,
    pub protein_target_g: i32,
    pub carbs_target_g: i32,
    pub fat_target_g: i32,
    pub sodium_limit_mg: i32,
    pub sugar_limit_g: i32,
    pub water_target_glasses: u8,
    pub if_enabled: bool,
    pub if_protocol: IfProtocol,
    pub if_started_epoch_ms: Option<f64>,
    pub streak_freeze_left: u8,
    pub onboarded: bool,
}

impl Default for UserProfile {
    fn default() -> Self {
        let mut p = Self {
            display_name: "ผู้ใช้งานหุ่นดี".to_string(),
            gender: Gender::Female,
            age_years: 30,
            height_cm: 162.0,
            start_weight_kg: 66.0,
            current_weight_kg: 66.0,
            target_weight_kg: 56.0,
            waist_cm: Some(80.0),
            activity_level: ActivityLevel::Light,
            pace_goal: PaceGoal::Balanced,
            daily_calorie_target: 1372,
            protein_target_g: 92,
            carbs_target_g: 149,
            fat_target_g: 41,
            sodium_limit_mg: 2000,
            sugar_limit_g: 24,
            water_target_glasses: 9,
            if_enabled: true,
            if_protocol: IfProtocol::If16_8,
            if_started_epoch_ms: None,
            streak_freeze_left: 2,
            onboarded: false,
        };
        crate::nutrition::apply_plan_to_profile(&mut p);
        p
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalyzedFoodItem {
    pub name: String,
    pub portion_unit: String,
    pub portion_amount: f64,
    pub calories: i32,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    pub sodium_mg: i32,
    pub sugar_g: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiAnalysisRequest {
    pub image_base64: Option<String>,
    pub mime_type: Option<String>,
    pub text_prompt: Option<String>,
    pub mode: String, // "plate_photo" | "nutrition_label" | "voice_text"
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiAnalysisResponse {
    pub meal_title: String,
    pub items: Vec<AnalyzedFoodItem>,
    pub dietitian_tip: String,
    pub engine_used: String,
    pub confidence_pct: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MealEntry {
    pub client_entry_id: String,
    pub logged_date: String,
    pub meal_slot: MealSlot,
    pub title: String,
    pub portion_label: String,
    pub calories: i32,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    pub sodium_mg: i32,
    pub sugar_g: f64,
    pub source_kind: String,
    pub items_breakdown: Vec<AnalyzedFoodItem>,
    pub created_epoch_ms: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct DailyMetric {
    pub metric_date: String,
    pub water_glasses: u8,
    pub weight_kg: Option<f64>,
    pub waist_cm: Option<f64>,
    pub clothes_fit: Option<String>,
    pub hunger_level: Option<u8>,
    pub mood_note: Option<String>,
    pub fasting_hours: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FavoriteMeal {
    pub client_fav_id: String,
    pub title: String,
    pub portion_label: String,
    pub calories: i32,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    pub sodium_mg: i32,
    pub sugar_g: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct AppStateData {
    pub profile: UserProfile,
    pub meals: Vec<MealEntry>,
    pub metrics: Vec<DailyMetric>,
    pub favorites: Vec<FavoriteMeal>,
    pub last_synced_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PublicRuntimeConfig {
    pub supabase_url: String,
    pub supabase_anon_key: String,
    pub gemini_cloud_configured: bool,
    pub gemini_model: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiMealSuggestRequest {
    pub remaining_kcal: i32,
    pub remaining_protein_g: f64,
    pub remaining_carbs_g: f64,
    pub remaining_fat_g: f64,
    pub current_sodium_mg: i32,
    pub sodium_limit_mg: i32,
    pub preference_th: String,
    pub venue_filter_th: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiMealSuggestResponse {
    pub suggestions: Vec<crate::recommender::NextMealSuggestion>,
    pub engine_used: String,
}
