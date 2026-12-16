use crate::models::AnalyzedFoodItem;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FoodCategory {
    SingleDish,
    SoupAndSalad,
    Convenience711,
    Beverage,
    FruitAndSnack,
}

impl FoodCategory {
    pub fn label_th(&self) -> &'static str {
        match self {
            FoodCategory::SingleDish => "อาหารตามสั่ง / จานเดียว",
            FoodCategory::SoupAndSalad => "ต้ม แกง ยำ ส้มตำ",
            FoodCategory::Convenience711 => "ร้านสะดวกซื้อ (7-Eleven)",
            FoodCategory::Beverage => "เครื่องดื่ม กาแฟ ชา",
            FoodCategory::FruitAndSnack => "ผลไม้ & ของว่างโปรตีน",
        }
    }

    pub fn all() -> [FoodCategory; 5] {
        [
            FoodCategory::SingleDish,
            FoodCategory::SoupAndSalad,
            FoodCategory::Convenience711,
            FoodCategory::Beverage,
            FoodCategory::FruitAndSnack,
        ]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThaiFoodTemplate {
    pub id: &'static str,
    pub name_th: &'static str,
    pub category: FoodCategory,
    pub default_unit_th: &'static str,
    pub base_rice_scoops: f64, // 0.0 หากไม่มีข้าว/เส้นเป็นฐาน
    pub calories: i32,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    pub sodium_mg: i32,
    pub sugar_g: f64,
    pub supports_cooking_mod: bool,
    pub is_sweet_drink: bool,
    pub barcode: Option<&'static str>,
    pub tags_th: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CookingMod {
    Normal,
    WaterStirFryOrLessOil,
    ExtraCrispyOrCreamy,
}

impl CookingMod {
    pub fn label_th(&self) -> &'static str {
        match self {
            CookingMod::Normal => "ปรุงปกติ",
            CookingMod::WaterStirFryOrLessOil => "ผัดน้ำ / น้ำมันน้อย (-75 แคล)",
            CookingMod::ExtraCrispyOrCreamy => "ทอดกรอบ / กะทิเข้มข้น (+85 แคล)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProteinAddon {
    None,
    BoiledEgg,
    FriedEgg,
    ExtraChickenBreast,
}

impl ProteinAddon {
    pub fn label_th(&self) -> &'static str {
        match self {
            ProteinAddon::None => "ไม่เพิ่มท็อปปิ้ง",
            ProteinAddon::BoiledEgg => "+ ไข่ต้ม 1 ฟอง (+75 แคล • โปรตีน +7g)",
            ProteinAddon::FriedEgg => "+ ไข่ดาว 1 ฟอง (+145 แคล • โปรตีน +7g)",
            ProteinAddon::ExtraChickenBreast => "+ เพิ่มอกไก่ล้วน 3 ช้อน (+95 แคล • โปรตีน +18g)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SweetnessLevel {
    Zero,
    Quarter,
    Half,
    Normal100,
}

impl SweetnessLevel {
    pub fn label_th(&self) -> &'static str {
        match self {
            SweetnessLevel::Zero => "ไม่หวาน 0% (ลดน้ำตาลสูงสุด)",
            SweetnessLevel::Quarter => "หวานน้อยมาก 25%",
            SweetnessLevel::Half => "หวานน้อย 50%",
            SweetnessLevel::Normal100 => "หวานปกติ 100%",
        }
    }

    pub fn sugar_factor(&self) -> f64 {
        match self {
            SweetnessLevel::Zero => 0.08,
            SweetnessLevel::Quarter => 0.30,
            SweetnessLevel::Half => 0.55,
            SweetnessLevel::Normal100 => 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CustomizedMealResult {
    pub display_title: String,
    pub portion_label: String,
    pub calories: i32,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    pub sodium_mg: i32,
    pub sugar_g: f64,
    pub breakdown: Vec<AnalyzedFoodItem>,
}

pub fn customize_thai_food(
    food: &ThaiFoodTemplate,
    rice_scoops: f64,
    cooking_mod: CookingMod,
    addon: ProteinAddon,
    sweetness: SweetnessLevel,
    servings_mult: f64,
) -> CustomizedMealResult {
    let mult = servings_mult.clamp(0.25, 5.0);
    let mut cal = food.calories as f64;
    let mut pro = food.protein_g;
    let mut carb = food.carbs_g;
    let mut fat = food.fat_g;
    let mut sod = food.sodium_mg as f64;
    let mut sug = food.sugar_g;

    let mut modifiers_desc = Vec::new();

    // ปรับปริมาณข้าว/เส้นเป็นทัพพี (1 ทัพพี ≈ 80 แคลอรี่, คาร์บ 18 กรัม, โปรตีน 2 กรัม)
    if food.base_rice_scoops > 0.0 {
        let diff_scoops = rice_scoops - food.base_rice_scoops;
        cal += diff_scoops * 80.0;
        carb = (carb + diff_scoops * 18.0).max(2.0);
        pro = (pro + diff_scoops * 1.8).max(1.0);
        modifiers_desc.push(format!("ข้าว/เส้น {:.1} ทัพพี", rice_scoops).replace(".0", ""));
    } else {
        modifiers_desc.push(format!("{} {:.1}", food.default_unit_th, mult).replace(".0", ""));
    }

    if food.supports_cooking_mod {
        match cooking_mod {
            CookingMod::Normal => {}
            CookingMod::WaterStirFryOrLessOil => {
                cal = (cal - 75.0).max(90.0);
                fat = (fat - 8.0).max(1.5);
                modifiers_desc.push("ผัดน้ำ/น้ำมันน้อย".to_string());
            }
            CookingMod::ExtraCrispyOrCreamy => {
                cal += 85.0;
                fat += 9.0;
                modifiers_desc.push("ทอด/กะทิเข้มข้น".to_string());
            }
        }
    }

    if food.is_sweet_drink {
        let removed_sugar = food.sugar_g * (1.0 - sweetness.sugar_factor());
        sug = (food.sugar_g - removed_sugar).max(0.0);
        carb = (carb - removed_sugar).max(0.0);
        cal = (cal - removed_sugar * 4.0).max(10.0);
        let sw_short = match sweetness {
            SweetnessLevel::Zero => "หวาน 0%",
            SweetnessLevel::Quarter => "หวาน 25%",
            SweetnessLevel::Half => "หวาน 50%",
            SweetnessLevel::Normal100 => "หวานปกติ",
        };
        modifiers_desc.push(sw_short.to_string());
    }

    cal *= mult;
    pro *= mult;
    carb *= mult;
    fat *= mult;
    sod *= mult;
    sug *= mult;

    let mut breakdown = vec![AnalyzedFoodItem {
        name: food.name_th.to_string(),
        portion_unit: food.default_unit_th.to_string(),
        portion_amount: mult,
        calories: cal.round() as i32,
        protein_g: (pro * 10.0).round() / 10.0,
        carbs_g: (carb * 10.0).round() / 10.0,
        fat_g: (fat * 10.0).round() / 10.0,
        sodium_mg: sod.round() as i32,
        sugar_g: (sug * 10.0).round() / 10.0,
    }];

    match addon {
        ProteinAddon::None => {}
        ProteinAddon::BoiledEgg => {
            cal += 75.0;
            pro += 7.0;
            carb += 0.6;
            fat += 5.0;
            sod += 65.0;
            modifiers_desc.push("+ ไข่ต้ม".to_string());
            breakdown.push(AnalyzedFoodItem {
                name: "ไข่ต้ม".to_string(),
                portion_unit: "ฟอง".to_string(),
                portion_amount: 1.0,
                calories: 75,
                protein_g: 7.0,
                carbs_g: 0.6,
                fat_g: 5.0,
                sodium_mg: 65,
                sugar_g: 0.0,
            });
        }
        ProteinAddon::FriedEgg => {
            cal += 145.0;
            pro += 7.0;
            carb += 0.8;
            fat += 12.5;
            sod += 95.0;
            modifiers_desc.push("+ ไข่ดาว".to_string());
            breakdown.push(AnalyzedFoodItem {
                name: "ไข่ดาว".to_string(),
                portion_unit: "ฟอง".to_string(),
                portion_amount: 1.0,
                calories: 145,
                protein_g: 7.0,
                carbs_g: 0.8,
                fat_g: 12.5,
                sodium_mg: 95,
                sugar_g: 0.0,
            });
        }
        ProteinAddon::ExtraChickenBreast => {
            cal += 95.0;
            pro += 18.0;
            fat += 2.0;
            sod += 120.0;
            modifiers_desc.push("+ เพิ่มอกไก่".to_string());
            breakdown.push(AnalyzedFoodItem {
                name: "เนื้ออกไก่ลวก/ย่างเพิ่ม".to_string(),
                portion_unit: "ช้อนกินข้าว".to_string(),
                portion_amount: 3.0,
                calories: 95,
                protein_g: 18.0,
                carbs_g: 0.0,
                fat_g: 2.0,
                sodium_mg: 120,
                sugar_g: 0.0,
            });
        }
    }

    CustomizedMealResult {
        display_title: food.name_th.to_string(),
        portion_label: modifiers_desc.join(" • "),
        calories: cal.round() as i32,
        protein_g: (pro * 10.0).round() / 10.0,
        carbs_g: (carb * 10.0).round() / 10.0,
        fat_g: (fat * 10.0).round() / 10.0,
        sodium_mg: sod.round() as i32,
        sugar_g: (sug * 10.0).round() / 10.0,
        breakdown,
    }
}

pub fn lookup_by_barcode(code: &str) -> Option<ThaiFoodTemplate> {
    let trimmed = code.trim();
    thai_food_catalog()
        .into_iter()
        .find(|item| item.barcode == Some(trimmed))
}

pub fn thai_food_catalog() -> Vec<ThaiFoodTemplate> {
    vec![
        // 1. อาหารตามสั่ง / จานเดียว
        ThaiFoodTemplate {
            id: "kaprao_chicken",
            name_th: "ข้าวกะเพราอกไก่สับ",
            category: FoodCategory::SingleDish,
            default_unit_th: "จาน",
            base_rice_scoops: 2.0,
            calories: 480,
            protein_g: 28.0,
            carbs_g: 52.0,
            fat_g: 16.0,
            sodium_mg: 980,
            sugar_g: 4.0,
            supports_cooking_mod: true,
            is_sweet_drink: false,
            barcode: None,
            tags_th: "โปรตีนสูง ตามสั่ง ยอดฮิต",
        },
        ThaiFoodTemplate {
            id: "kaprao_pork",
            name_th: "ข้าวกะเพราหมูสับ",
            category: FoodCategory::SingleDish,
            default_unit_th: "จาน",
            base_rice_scoops: 2.0,
            calories: 560,
            protein_g: 23.0,
            carbs_g: 52.0,
            fat_g: 28.0,
            sodium_mg: 1050,
            sugar_g: 4.5,
            supports_cooking_mod: true,
            is_sweet_drink: false,
            barcode: None,
            tags_th: "ตามสั่ง หมูสับ",
        },
        ThaiFoodTemplate {
            id: "khao_man_kai_boil",
            name_th: "ข้าวมันไก่ต้ม (ไม่เอาหนัง)",
            category: FoodCategory::SingleDish,
            default_unit_th: "จาน",
            base_rice_scoops: 2.0,
            calories: 490,
            protein_g: 29.0,
            carbs_g: 58.0,
            fat_g: 14.0,
            sodium_mg: 890,
            sugar_g: 3.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            tags_th: "โปรตีนดี ลอกหนัง",
        },
        ThaiFoodTemplate {
            id: "khao_man_kai_skin",
            name_th: "ข้าวมันไก่ปกติ (ติดหนัง)",
            category: FoodCategory::SingleDish,
            default_unit_th: "จาน",
            base_rice_scoops: 2.0,
            calories: 615,
            protein_g: 26.0,
            carbs_g: 58.0,
            fat_g: 29.0,
            sodium_mg: 960,
            sugar_g: 3.5,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            tags_th: "จานเดียว",
        },
        ThaiFoodTemplate {
            id: "jok_pork_egg",
            name_th: "โจ๊กหมูสับใส่ไข่ลวก",
            category: FoodCategory::SingleDish,
            default_unit_th: "ชาม",
            base_rice_scoops: 1.5,
            calories: 340,
            protein_g: 20.0,
            carbs_g: 38.0,
            fat_g: 11.0,
            sodium_mg: 780,
            sugar_g: 1.5,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            tags_th: "มื้อเช้า ย่อยง่าย",
        },
        ThaiFoodTemplate {
            id: "rad_na_chicken",
            name_th: "ก๋วยเตี๋ยวน้ำใสลูกชิ้นอกไก่/หมูชิ้น",
            category: FoodCategory::SingleDish,
            default_unit_th: "ชาม",
            base_rice_scoops: 1.5,
            calories: 350,
            protein_g: 24.0,
            carbs_g: 42.0,
            fat_g: 8.5,
            sodium_mg: 1280,
            sugar_g: 4.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            tags_th: "แคลอรี่ต่ำ เลี่ยงซดน้ำซุปหมดชาม",
        },
        ThaiFoodTemplate {
            id: "pad_thai_shrimp",
            name_th: "ผัดไทยกุ้งสด",
            category: FoodCategory::SingleDish,
            default_unit_th: "จาน",
            base_rice_scoops: 2.0,
            calories: 545,
            protein_g: 21.0,
            carbs_g: 68.0,
            fat_g: 20.0,
            sodium_mg: 1120,
            sugar_g: 14.0,
            supports_cooking_mod: true,
            is_sweet_drink: false,
            barcode: None,
            tags_th: "เส้นจันท์ น้ำตาลซอสผัดไทย",
        },
        ThaiFoodTemplate {
            id: "suki_nam_chicken",
            name_th: "สุกี้น้ำอกไก่/ทะเล (วุ้นเส้น 1 ทัพพี)",
            category: FoodCategory::SingleDish,
            default_unit_th: "ชาม",
            base_rice_scoops: 1.0,
            calories: 320,
            protein_g: 27.0,
            carbs_g: 34.0,
            fat_g: 7.5,
            sodium_mg: 1150,
            sugar_g: 6.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            tags_th: "เมนูคุมน้ำหนักยอดนิยม ผักเยอะ",
        },
        ThaiFoodTemplate {
            id: "khao_kha_moo_lean",
            name_th: "ข้าวขาหมูเนื้อล้วน (ไม่เอาหนัง)",
            category: FoodCategory::SingleDish,
            default_unit_th: "จาน",
            base_rice_scoops: 2.0,
            calories: 530,
            protein_g: 30.0,
            carbs_g: 56.0,
            fat_g: 19.0,
            sodium_mg: 1090,
            sugar_g: 7.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            tags_th: "เลือกสั่งเนื้อล้วนช่วยลดไขมันได้มาก",
        },
        ThaiFoodTemplate {
            id: "brown_rice_plain",
            name_th: "ข้าวกล้องหุงสุก",
            category: FoodCategory::SingleDish,
            default_unit_th: "ทัพพี",
            base_rice_scoops: 1.0,
            calories: 80,
            protein_g: 2.2,
            carbs_g: 17.5,
            fat_g: 0.6,
            sodium_mg: 5,
            sugar_g: 0.2,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            tags_th: "คาร์บเชิงซ้อน ใยอาหารสูง",
        },
        // 2. ต้ม แกง ยำ ส้มตำ
        ThaiFoodTemplate {
            id: "kao_lao_chicken",
            name_th: "เกาเหลาไก่ฉีก/หมูตุ๋น (ไม่เจียวกระเทียม)",
            category: FoodCategory::SoupAndSalad,
            default_unit_th: "ชาม",
            base_rice_scoops: 0.0,
            calories: 240,
            protein_g: 28.0,
            carbs_g: 10.0,
            fat_g: 9.0,
            sodium_mg: 1100,
            sugar_g: 3.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            tags_th: "คาร์บต่ำ โปรตีนสูง มื้อเย็นแนะนำ",
        },
        ThaiFoodTemplate {
            id: "som_tum_thai",
            name_th: "ส้มตำไทย (ไม่ใส่ผงชูรส)",
            category: FoodCategory::SoupAndSalad,
            default_unit_th: "จาน",
            base_rice_scoops: 0.0,
            calories: 145,
            protein_g: 4.5,
            carbs_g: 24.0,
            fat_g: 3.5,
            sodium_mg: 1350,
            sugar_g: 15.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            tags_th: "แคลต่ำแต่ระวังโซเดียมและน้ำตาลปี๊บ",
        },
        ThaiFoodTemplate {
            id: "gai_yang_breast",
            name_th: "อกไก่ย่างลอกหนัง",
            category: FoodCategory::SoupAndSalad,
            default_unit_th: "ชิ้นกลาง",
            base_rice_scoops: 0.0,
            calories: 195,
            protein_g: 34.0,
            carbs_g: 3.0,
            fat_g: 4.5,
            sodium_mg: 540,
            sugar_g: 2.5,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            tags_th: "สุดยอดโปรตีนลีน ทานคู่ส้มตำ",
        },
        ThaiFoodTemplate {
            id: "tom_jued_tofu",
            name_th: "ต้มจืดเต้าหู้ไข่หมูสับผักกาดขาว",
            category: FoodCategory::SoupAndSalad,
            default_unit_th: "ถ้วย",
            base_rice_scoops: 0.0,
            calories: 190,
            protein_g: 16.0,
            carbs_g: 8.0,
            fat_g: 10.0,
            sodium_mg: 780,
            sugar_g: 2.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            tags_th: "สบายท้อง ผักเยอะ",
        },
        ThaiFoodTemplate {
            id: "larb_kai",
            name_th: "ลาบอกไก่สับสมุนไพร",
            category: FoodCategory::SoupAndSalad,
            default_unit_th: "จาน",
            base_rice_scoops: 0.0,
            calories: 210,
            protein_g: 29.0,
            carbs_g: 9.0,
            fat_g: 6.0,
            sodium_mg: 990,
            sugar_g: 2.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            tags_th: "โปรตีนสูง ไร้น้ำมันผัด",
        },
        ThaiFoodTemplate {
            id: "green_curry_chicken",
            name_th: "แกงเขียวหวานไก่ (มีกะทิ)",
            category: FoodCategory::SoupAndSalad,
            default_unit_th: "ถ้วย",
            base_rice_scoops: 0.0,
            calories: 285,
            protein_g: 18.0,
            carbs_g: 11.0,
            fat_g: 19.0,
            sodium_mg: 940,
            sugar_g: 5.5,
            supports_cooking_mod: true,
            is_sweet_drink: false,
            barcode: None,
            tags_th: "แกงกะทิ แนะนำตักแต่เนื้อเลี่ยงซดน้ำแกง",
        },
        ThaiFoodTemplate {
            id: "yum_woon_sen_seafood",
            name_th: "ยำวุ้นเส้นกุ้งหมึกสับ",
            category: FoodCategory::SoupAndSalad,
            default_unit_th: "จาน",
            base_rice_scoops: 1.0,
            calories: 245,
            protein_g: 19.0,
            carbs_g: 32.0,
            fat_g: 4.0,
            sodium_mg: 1290,
            sugar_g: 9.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            tags_th: "ไขมันต่ำ ระวังโซเดียมน้ำยำ",
        },
        // 3. ร้านสะดวกซื้อ 7-Eleven (พร้อมบาร์โค้ดจำลองมาตรฐานไทย 885...)
        ThaiFoodTemplate {
            id: "711_chicken_breast",
            name_th: "อกไก่นุ่มพร้อมทาน (ร้านสะดวกซื้อ)",
            category: FoodCategory::Convenience711,
            default_unit_th: "ซอง (90g)",
            base_rice_scoops: 0.0,
            calories: 100,
            protein_g: 20.0,
            carbs_g: 1.5,
            fat_g: 1.5,
            sodium_mg: 340,
            sugar_g: 1.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: Some("8850123001012"),
            tags_th: "7-Eleven โปรตีนล้วน โซเดียมต่ำ",
        },
        ThaiFoodTemplate {
            id: "711_soft_boiled_eggs",
            name_th: "ไข่ต้มยางมะตูม / ไข่ลวก (แพ็ก 2 ฟอง)",
            category: FoodCategory::Convenience711,
            default_unit_th: "แพ็ก 2 ฟอง",
            base_rice_scoops: 0.0,
            calories: 150,
            protein_g: 14.0,
            carbs_g: 1.2,
            fat_g: 10.0,
            sodium_mg: 140,
            sugar_g: 0.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: Some("8850123001029"),
            tags_th: "7-Eleven อิ่มนาน โปรตีนคุณภาพสูง",
        },
        ThaiFoodTemplate {
            id: "711_whey_milk",
            name_th: "นมไฮโปรตีนสูตรไม่เติมน้ำตาลทราย",
            category: FoodCategory::Convenience711,
            default_unit_th: "ขวด (350ml)",
            base_rice_scoops: 0.0,
            calories: 180,
            protein_g: 28.0,
            carbs_g: 10.0,
            fat_g: 3.0,
            sodium_mg: 210,
            sugar_g: 6.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: Some("8850123001036"),
            tags_th: "7-Eleven เติมโปรตีนหลังออกกำลังกาย",
        },
        ThaiFoodTemplate {
            id: "711_soy_milk_unsweet",
            name_th: "น้ำเต้าหู้โทฟุซัง / นมถั่วเหลืองไม่หวาน",
            category: FoodCategory::Convenience711,
            default_unit_th: "ขวด",
            base_rice_scoops: 0.0,
            calories: 95,
            protein_g: 8.0,
            carbs_g: 5.0,
            fat_g: 4.5,
            sodium_mg: 75,
            sugar_g: 1.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: Some("8850123001043"),
            tags_th: "7-Eleven น้ำตาลต่ำ รองท้องก่อนนอนได้",
        },
        ThaiFoodTemplate {
            id: "711_greek_yogurt",
            name_th: "กรีกโยเกิร์ตธรรมชาติ (ไขมันต่ำ)",
            category: FoodCategory::Convenience711,
            default_unit_th: "ถ้วย",
            base_rice_scoops: 0.0,
            calories: 120,
            protein_g: 11.0,
            carbs_g: 9.0,
            fat_g: 3.5,
            sodium_mg: 85,
            sugar_g: 6.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: Some("8850123001050"),
            tags_th: "7-Eleven โพรไบโอติกส์ดีต่อลำไส้",
        },
        ThaiFoodTemplate {
            id: "711_tuna_salad",
            name_th: "สลัดทูน่าในน้ำแร่ + ผักสด (น้ำสลัดใส)",
            category: FoodCategory::Convenience711,
            default_unit_th: "กล่อง",
            base_rice_scoops: 0.0,
            calories: 195,
            protein_g: 21.0,
            carbs_g: 14.0,
            fat_g: 6.0,
            sodium_mg: 490,
            sugar_g: 5.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: Some("8850123001067"),
            tags_th: "7-Eleven จานสุขภาพ 2:1:1",
        },
        // 4. เครื่องดื่ม (รองรับปรับระดับความหวาน!)
        ThaiFoodTemplate {
            id: "americano_iced",
            name_th: "อเมริกาโน่เย็น / กาแฟดำ",
            category: FoodCategory::Beverage,
            default_unit_th: "แก้ว (16oz)",
            base_rice_scoops: 0.0,
            calories: 75,
            protein_g: 0.5,
            carbs_g: 18.0,
            fat_g: 0.0,
            sodium_mg: 15,
            sugar_g: 17.0,
            supports_cooking_mod: false,
            is_sweet_drink: true,
            barcode: None,
            tags_th: "สั่งไม่หวาน 0% เหลือเพียง 15 แคลอรี่",
        },
        ThaiFoodTemplate {
            id: "thai_tea",
            name_th: "ชาไทยเย็นใส่นม",
            category: FoodCategory::Beverage,
            default_unit_th: "แก้ว (16oz)",
            base_rice_scoops: 0.0,
            calories: 290,
            protein_g: 4.0,
            carbs_g: 46.0,
            fat_g: 10.0,
            sodium_mg: 95,
            sugar_g: 38.0,
            supports_cooking_mod: false,
            is_sweet_drink: true,
            barcode: None,
            tags_th: "ลดระดับความหวานช่วยตัดน้ำตาลได้มาก",
        },
        ThaiFoodTemplate {
            id: "matcha_latte",
            name_th: "มัทฉะลาเต้นมสดเย็น",
            category: FoodCategory::Beverage,
            default_unit_th: "แก้ว (16oz)",
            base_rice_scoops: 0.0,
            calories: 220,
            protein_g: 6.5,
            carbs_g: 32.0,
            fat_g: 7.0,
            sodium_mg: 105,
            sugar_g: 24.0,
            supports_cooking_mod: false,
            is_sweet_drink: true,
            barcode: None,
            tags_th: "สารต้านอนุมูลอิสระสูง แนะนำหวาน 25%",
        },
        ThaiFoodTemplate {
            id: "boba_milk_tea",
            name_th: "ชานมไข่มุก",
            category: FoodCategory::Beverage,
            default_unit_th: "แก้ว",
            base_rice_scoops: 0.0,
            calories: 360,
            protein_g: 3.0,
            carbs_g: 64.0,
            fat_g: 10.5,
            sodium_mg: 110,
            sugar_g: 42.0,
            supports_cooking_mod: false,
            is_sweet_drink: true,
            barcode: None,
            tags_th: "ของรางวัลนานๆ ครั้ง แนะนำสั่งหวาน 25%",
        },
        // 5. ผลไม้ & ของว่าง
        ThaiFoodTemplate {
            id: "guava_fresh",
            name_th: "ฝรั่งสด (ไม่จิ้มพริกเกลือหวาน)",
            category: FoodCategory::FruitAndSnack,
            default_unit_th: "ครึ่งลูกใหญ่",
            base_rice_scoops: 0.0,
            calories: 60,
            protein_g: 1.5,
            carbs_g: 14.0,
            fat_g: 0.4,
            sodium_mg: 10,
            sugar_g: 8.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            tags_th: "วิตามินซีสูง ใยอาหารแน่น อิ่มท้อง",
        },
        ThaiFoodTemplate {
            id: "banana_namwa",
            name_th: "กล้วยน้ำว้าสุกพอดี",
            category: FoodCategory::FruitAndSnack,
            default_unit_th: "ผล",
            base_rice_scoops: 0.0,
            calories: 65,
            protein_g: 1.0,
            carbs_g: 15.0,
            fat_g: 0.2,
            sodium_mg: 5,
            sugar_g: 9.5,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            tags_th: "พลังงานก่อนออกกำลังกายชั้นดี",
        },
        ThaiFoodTemplate {
            id: "papaya_ripe",
            name_th: "มะละกอสุกหั่นชิ้น",
            category: FoodCategory::FruitAndSnack,
            default_unit_th: "ชุด (8 ชิ้นคำ)",
            base_rice_scoops: 0.0,
            calories: 60,
            protein_g: 0.8,
            carbs_g: 14.5,
            fat_g: 0.2,
            sodium_mg: 10,
            sugar_g: 10.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            tags_th: "ช่วยระบบขับถ่าย 1 ส่วนผลไม้ไทย",
        },
        ThaiFoodTemplate {
            id: "almonds_roasted",
            name_th: "อัลมอนด์อบธรรมชาติ (ไม่คลุกเกลือ)",
            category: FoodCategory::FruitAndSnack,
            default_unit_th: "กำมือเล็ก (20 เม็ด)",
            base_rice_scoops: 0.0,
            calories: 140,
            protein_g: 5.0,
            carbs_g: 5.0,
            fat_g: 12.0,
            sodium_mg: 5,
            sugar_g: 1.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: Some("8850123001074"),
            tags_th: "ไขมันดี ลดความอยากของหวาน",
        },
    ]
}
