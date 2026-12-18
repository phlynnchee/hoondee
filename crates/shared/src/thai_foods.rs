use crate::models::AnalyzedFoodItem;
use crate::nutrition::{reconcile_food_item_macros, reconcile_macro_energy};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FoodCategory {
    WeightControlSet,
    SingleDish,
    SoupAndSalad,
    Convenience711,
    Beverage,
    FruitAndSnack,
}

impl FoodCategory {
    pub fn label_th(&self) -> &'static str {
        match self {
            FoodCategory::WeightControlSet => "เมนูคุมน้ำหนักแนะนำ & คลีน",
            FoodCategory::SingleDish => "อาหารตามสั่ง / จานเดียว",
            FoodCategory::SoupAndSalad => "ต้ม แกง ยำ ส้มตำ",
            FoodCategory::Convenience711 => "ร้านสะดวกซื้อ (7-Eleven / ซูเปอร์)",
            FoodCategory::Beverage => "เครื่องดื่ม กาแฟ ชา",
            FoodCategory::FruitAndSnack => "ผลไม้ & ของว่างโปรตีน",
        }
    }

    pub fn all() -> [FoodCategory; 6] {
        [
            FoodCategory::WeightControlSet,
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
    pub where_to_buy_th: &'static str,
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
            CookingMod::WaterStirFryOrLessOil => "ผัดน้ำ / น้ำมันน้อย (ลดไขมัน ~8g)",
            CookingMod::ExtraCrispyOrCreamy => "ทอดกรอบ / กะทิเข้มข้น (+ไขมัน 9g)",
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
            ProteinAddon::FriedEgg => "+ ไข่ดาว 1 ฟอง (+144 แคล • โปรตีน +7g)",
            ProteinAddon::ExtraChickenBreast => "+ เพิ่มอกไก่ล้วน 3 ช้อน (+90 แคล • โปรตีน +18g)",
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
            SweetnessLevel::Zero => 0.06,
            SweetnessLevel::Quarter => 0.28,
            SweetnessLevel::Half => 0.52,
            SweetnessLevel::Normal100 => 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CustomizedMealResult {
    pub display_title: String,
    pub portion_label: String,
    pub where_to_buy_th: String,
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
    // หากเมนูควบคุมด้วยทัพพีข้าว/เส้น ให้ใช้จำนวนจานหลัก = 1.0 เพื่อไม่ให้ตัวคูณค้างจากเมนูอื่นมาซ้อนทับ
    let mult = if food.base_rice_scoops > 0.0 {
        1.0
    } else {
        servings_mult.clamp(0.25, 5.0)
    };

    let mut pro = food.protein_g;
    let mut carb = food.carbs_g;
    let mut fat = food.fat_g;
    let mut sod = food.sodium_mg as f64;
    let mut sug = food.sugar_g.min(food.carbs_g);

    let mut modifiers_desc = Vec::new();

    // ปรับปริมาณข้าว/เส้นเป็นทัพพี (1 ทัพพี = คาร์บ 18g, โปรตีน 2.0g, ไขมัน 0.3g ≈ 83 แคลอรี่)
    if food.base_rice_scoops > 0.0 {
        let clamped_scoops = rice_scoops.clamp(0.0, 5.0);
        let diff_scoops = clamped_scoops - food.base_rice_scoops;
        carb = (carb + diff_scoops * 18.0).max(1.0);
        pro = (pro + diff_scoops * 2.0).max(1.0);
        if food.id.contains("khao_man") || food.id.contains("fried_rice") {
            fat = (fat + diff_scoops * 3.0).max(1.5);
        } else {
            fat = (fat + diff_scoops * 0.3).max(0.3);
        }
        sug = sug.min(carb);
        modifiers_desc.push(format!("ข้าว/เส้น {:.1} ทัพพี", clamped_scoops).replace(".0", ""));
    } else {
        modifiers_desc.push(format!("{} {:.1}", food.default_unit_th, mult).replace(".0", ""));
    }

    if food.supports_cooking_mod {
        match cooking_mod {
            CookingMod::Normal => {}
            CookingMod::WaterStirFryOrLessOil => {
                // หักเฉพาะปริมาณไขมันที่ลดได้จริง เพื่อไม่ให้ผิดกฎพลังงาน Atwater 4P + 4C + 9F
                let new_fat = (fat - 8.0).max(1.5);
                fat = new_fat;
                modifiers_desc.push("ผัดน้ำ/น้ำมันน้อย".to_string());
            }
            CookingMod::ExtraCrispyOrCreamy => {
                fat += 9.0;
                modifiers_desc.push("ทอด/กะทิเข้มข้น".to_string());
            }
        }
    }

    if food.is_sweet_drink {
        let removed_sugar = sug * (1.0 - sweetness.sugar_factor());
        sug = (sug - removed_sugar).max(0.0);
        carb = (carb - removed_sugar).max(sug);
        let sw_short = match sweetness {
            SweetnessLevel::Zero => "หวาน 0%",
            SweetnessLevel::Quarter => "หวาน 25%",
            SweetnessLevel::Half => "หวาน 50%",
            SweetnessLevel::Normal100 => "หวานปกติ",
        };
        modifiers_desc.push(sw_short.to_string());
    }

    pro *= mult;
    carb *= mult;
    fat *= mult;
    sod *= mult;
    sug *= mult;

    // คำนวณแคลอรี่ของจานหลักจากสารอาหารจริงตามสมการ Atwater 4P + 4C + 9F
    let base_atwater_cal = (pro * 4.0 + carb * 4.0 + fat * 9.0).round() as i32;
    let main_item = reconcile_food_item_macros(AnalyzedFoodItem {
        name: food.name_th.to_string(),
        portion_unit: if food.base_rice_scoops > 0.0 {
            "จาน".to_string()
        } else {
            food.default_unit_th.to_string()
        },
        portion_amount: mult,
        calories: base_atwater_cal,
        protein_g: pro,
        carbs_g: carb,
        fat_g: fat,
        sodium_mg: sod.round() as i32,
        sugar_g: sug,
    });

    let mut breakdown = vec![main_item.clone()];
    let mut total_pro = main_item.protein_g;
    let mut total_carb = main_item.carbs_g;
    let mut total_fat = main_item.fat_g;
    let mut total_sod = main_item.sodium_mg;
    let mut total_sug = main_item.sugar_g;

    match addon {
        ProteinAddon::None => {}
        ProteinAddon::BoiledEgg => {
            modifiers_desc.push("+ ไข่ต้ม".to_string());
            let egg = reconcile_food_item_macros(AnalyzedFoodItem {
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
            total_pro += egg.protein_g;
            total_carb += egg.carbs_g;
            total_fat += egg.fat_g;
            total_sod += egg.sodium_mg;
            total_sug += egg.sugar_g;
            breakdown.push(egg);
        }
        ProteinAddon::FriedEgg => {
            modifiers_desc.push("+ ไข่ดาว".to_string());
            let egg = reconcile_food_item_macros(AnalyzedFoodItem {
                name: "ไข่ดาว".to_string(),
                portion_unit: "ฟอง".to_string(),
                portion_amount: 1.0,
                calories: 144,
                protein_g: 7.0,
                carbs_g: 0.8,
                fat_g: 12.5,
                sodium_mg: 95,
                sugar_g: 0.0,
            });
            total_pro += egg.protein_g;
            total_carb += egg.carbs_g;
            total_fat += egg.fat_g;
            total_sod += egg.sodium_mg;
            total_sug += egg.sugar_g;
            breakdown.push(egg);
        }
        ProteinAddon::ExtraChickenBreast => {
            modifiers_desc.push("+ เพิ่มอกไก่".to_string());
            let chk = reconcile_food_item_macros(AnalyzedFoodItem {
                name: "เนื้ออกไก่ลวก/ย่างเพิ่ม".to_string(),
                portion_unit: "ช้อนกินข้าว".to_string(),
                portion_amount: 3.0,
                calories: 90,
                protein_g: 18.0,
                carbs_g: 0.0,
                fat_g: 2.0,
                sodium_mg: 120,
                sugar_g: 0.0,
            });
            total_pro += chk.protein_g;
            total_carb += chk.carbs_g;
            total_fat += chk.fat_g;
            total_sod += chk.sodium_mg;
            total_sug += chk.sugar_g;
            breakdown.push(chk);
        }
    }

    let raw_cal = (total_pro * 4.0 + total_carb * 4.0 + total_fat * 9.0).round() as i32;
    let (final_cal, fp, fc, ff, fsod, fsug) = reconcile_macro_energy(
        raw_cal,
        total_pro,
        total_carb,
        total_fat,
        total_sod,
        total_sug,
    );

    CustomizedMealResult {
        display_title: food.name_th.to_string(),
        portion_label: modifiers_desc.join(" • "),
        where_to_buy_th: food.where_to_buy_th.to_string(),
        calories: final_cal,
        protein_g: fp,
        carbs_g: fc,
        fat_g: ff,
        sodium_mg: fsod,
        sugar_g: fsug,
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
        // ===== หมวด 0: เมนูคุมน้ำหนักแนะนำ & คลีนหาซื้อง่าย =====
        ThaiFoodTemplate {
            id: "clean_riceberry_chicken_jaew",
            name_th: "ข้าวไรซ์เบอร์รี่อกไก่ย่างน้ำจิ้มแจ่ว + ผักลวก",
            category: FoodCategory::WeightControlSet,
            default_unit_th: "กล่อง",
            base_rice_scoops: 1.5,
            calories: 345, // 32*4 + 36*4 + 8*9 = 128 + 144 + 72 = 344
            protein_g: 32.0,
            carbs_g: 36.0,
            fat_g: 8.0,
            sodium_mg: 580,
            sugar_g: 3.5,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: Some("8850123002019"),
            where_to_buy_th: "7-Eleven โซนตู้แช่ / ร้านอาหารคลีน / GrabFood",
            tags_th: "คุมน้ำหนัก โปรตีนสูง จาน 2:1:1",
        },
        ThaiFoodTemplate {
            id: "clean_salmon_steak_salad",
            name_th: "สเต็กปลาแซลมอนย่างเกลือ + สลัดผักสด",
            category: FoodCategory::WeightControlSet,
            default_unit_th: "จาน",
            base_rice_scoops: 0.0,
            calories: 355, // 31*4 + 12*4 + 20*9 = 124 + 48 + 180 = 352
            protein_g: 31.0,
            carbs_g: 12.0,
            fat_g: 20.0,
            sodium_mg: 430,
            sugar_g: 4.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "Tops / Gourmet Market / Sizzler / ร้านสเต็กในห้าง",
            tags_th: "โอเมก้า 3 สูง คาร์บต่ำ โซเดียมต่ำ",
        },
        ThaiFoodTemplate {
            id: "clean_steamed_fish_lime",
            name_th: "ปลากะพงนึ่งมะนาว + ข้าวกล้อง 1 ทัพพี + ผักลวก",
            category: FoodCategory::WeightControlSet,
            default_unit_th: "ชุด",
            base_rice_scoops: 1.0,
            calories: 295, // 32*4 + 26*4 + 7*9 = 128 + 104 + 63 = 295
            protein_g: 32.0,
            carbs_g: 26.0,
            fat_g: 7.0,
            sodium_mg: 690,
            sugar_g: 3.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ศูนย์อาหารในห้าง (ฟู้ดคอร์ท) / ร้านอาหารไทยทั่วไป",
            tags_th: "ย่อยง่าย ไขมันต่ำ อิ่มนาน",
        },
        ThaiFoodTemplate {
            id: "clean_miang_pla_pao",
            name_th: "เมี่ยงปลานิลเผาเกลือ + ผักสดตะกร้าใหญ่ (เส้นหมี่ 1 จับ)",
            category: FoodCategory::WeightControlSet,
            default_unit_th: "ชุด (ทาน 1 คน)",
            base_rice_scoops: 1.0,
            calories: 320, // 35*4 + 27*4 + 8*9 = 140 + 108 + 72 = 320
            protein_g: 35.0,
            carbs_g: 27.0,
            fat_g: 8.0,
            sodium_mg: 620,
            sugar_g: 5.5,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ตลาดนัดเย็น / หน้าห้างโลตัส-บิ๊กซี / ร้านเมี่ยงปลาเผา",
            tags_th: "มื้อเย็นลดพุงยอดฮิต ผักเยอะมาก",
        },
        ThaiFoodTemplate {
            id: "clean_wholewheat_chicken_sandwich",
            name_th: "แซนด์วิชขนมปังโฮลวีตอกไก่ + ไข่ต้ม (ไม่ทาเนยเทียม)",
            category: FoodCategory::WeightControlSet,
            default_unit_th: "คู่",
            base_rice_scoops: 0.0,
            calories: 290, // 23*4 + 28*4 + 9.5*9 = 92 + 112 + 85.5 = 289.5
            protein_g: 23.0,
            carbs_g: 28.0,
            fat_g: 9.5,
            sodium_mg: 480,
            sugar_g: 4.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: Some("8850123002026"),
            where_to_buy_th: "7-Eleven / Subway / ร้านกาแฟและเบเกอรี่สุขภาพ",
            tags_th: "มื้อเช้าเร่งด่วน ใยอาหารสูง",
        },
        ThaiFoodTemplate {
            id: "clean_oatmeal_soy_egg",
            name_th: "ข้าวโอ๊ตต้มน้ำเต้าหู้ไม่หวาน + ไข่ลวก 2 ฟอง",
            category: FoodCategory::WeightControlSet,
            default_unit_th: "ชาม",
            base_rice_scoops: 0.0,
            calories: 325, // 22*4 + 31*4 + 12.5*9 = 88 + 124 + 112.5 = 324.5
            protein_g: 22.0,
            carbs_g: 31.0,
            fat_g: 12.5,
            sodium_mg: 215,
            sugar_g: 2.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ซื้อวัตถุดิบจาก 7-Eleven / Lotus's / Tops ชงได้ใน 3 นาที",
            tags_th: "ลดคอเลสเตอรอล โซเดียมต่ำมาก",
        },
        ThaiFoodTemplate {
            id: "clean_shabu_clear_set",
            name_th: "ชาบูน้ำใส (สันในหมู/อกไก่ + เต้าหู้ + ผักสด ไม่ซดน้ำซุป)",
            category: FoodCategory::WeightControlSet,
            default_unit_th: "มื้อ (อิ่มพอดี)",
            base_rice_scoops: 0.0,
            calories: 380, // 42*4 + 18*4 + 15.5*9 = 168 + 72 + 139.5 = 379.5
            protein_g: 42.0,
            carbs_g: 18.0,
            fat_g: 15.5,
            sodium_mg: 950,
            sugar_g: 5.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "MK สุกี้ / ตี๋น้อย / โมโม่ / ร้านชาบูในห้าง (เลือกซุปใส)",
            tags_th: "ทานนอกบ้านกับเพื่อนได้โดยไม่หลุดแผน",
        },
        ThaiFoodTemplate {
            id: "clean_khao_tom_pla",
            name_th: "ข้าวต้มปลากะพงน้ำใส (ไม่ใส่กระเทียมเจียว)",
            category: FoodCategory::WeightControlSet,
            default_unit_th: "ชาม",
            base_rice_scoops: 1.5,
            calories: 285, // 26*4 + 34*4 + 5*9 = 104 + 136 + 45 = 285
            protein_g: 26.0,
            carbs_g: 34.0,
            fat_g: 5.0,
            sodium_mg: 790,
            sugar_g: 1.5,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ร้านข้าวต้มปลาโต้รุ่ง / ศูนย์อาหารโรงพยาบาลและห้าง",
            tags_th: "มื้อเย็นเบาๆ ย่อยง่าย แคลต่ำ",
        },

        // ===== หมวด 1: อาหารตามสั่ง / จานเดียว =====
        ThaiFoodTemplate {
            id: "kaprao_chicken",
            name_th: "ข้าวกะเพราอกไก่สับ",
            category: FoodCategory::SingleDish,
            default_unit_th: "จาน",
            base_rice_scoops: 2.0,
            calories: 464, // 28*4 + 52*4 + 16*9 = 112 + 208 + 144 = 464
            protein_g: 28.0,
            carbs_g: 52.0,
            fat_g: 16.0,
            sodium_mg: 980,
            sugar_g: 4.0,
            supports_cooking_mod: true,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ร้านอาหารตามสั่งทั่วไป / ฟู้ดคอร์ท",
            tags_th: "โปรตีนสูง ตามสั่ง สั่งผัดน้ำลดแคลได้อีก",
        },
        ThaiFoodTemplate {
            id: "kaprao_pork",
            name_th: "ข้าวกะเพราหมูสับ",
            category: FoodCategory::SingleDish,
            default_unit_th: "จาน",
            base_rice_scoops: 2.0,
            calories: 552, // 23*4 + 52*4 + 28*9 = 92 + 208 + 252 = 552
            protein_g: 23.0,
            carbs_g: 52.0,
            fat_g: 28.0,
            sodium_mg: 1050,
            sugar_g: 4.5,
            supports_cooking_mod: true,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ร้านอาหารตามสั่งทั่วไป",
            tags_th: "ตามสั่ง แนะนำเปลี่ยนเป็นหมูชิ้นหรืออกไก่",
        },
        ThaiFoodTemplate {
            id: "pad_pak_chicken_rice",
            name_th: "ข้าวผัดผักรวมมิตรอกไก่ (น้ำมันน้อย)",
            category: FoodCategory::SingleDish,
            default_unit_th: "จาน",
            base_rice_scoops: 1.5,
            calories: 378, // 25*4 + 42*4 + 12*9 = 100 + 168 + 108 = 376
            protein_g: 25.0,
            carbs_g: 42.0,
            fat_g: 12.0,
            sodium_mg: 760,
            sugar_g: 4.0,
            supports_cooking_mod: true,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ร้านอาหารตามสั่งทั่วไป / โรงอาหารออฟฟิศ",
            tags_th: "ได้ผัก 2 ส่วนตามสูตร 2:1:1",
        },
        ThaiFoodTemplate {
            id: "khao_man_kai_boil",
            name_th: "ข้าวมันไก่ต้ม (สั่งไม่เอาหนัง)",
            category: FoodCategory::SingleDish,
            default_unit_th: "จาน",
            base_rice_scoops: 2.0,
            calories: 474, // 29*4 + 58*4 + 14*9 = 116 + 232 + 126 = 474
            protein_g: 29.0,
            carbs_g: 58.0,
            fat_g: 14.0,
            sodium_mg: 890,
            sugar_g: 3.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ร้านข้าวมันไก่ทั่วไป / ศูนย์อาหาร",
            tags_th: "โปรตีนดี สั่งเปลี่ยนเป็นข้าวสวยยิ่งลดไขมัน",
        },
        ThaiFoodTemplate {
            id: "khao_man_kai_skin",
            name_th: "ข้าวมันไก่ปกติ (ติดหนัง)",
            category: FoodCategory::SingleDish,
            default_unit_th: "จาน",
            base_rice_scoops: 2.0,
            calories: 597, // 26*4 + 58*4 + 29*9 = 104 + 232 + 261 = 597
            protein_g: 26.0,
            carbs_g: 58.0,
            fat_g: 29.0,
            sodium_mg: 960,
            sugar_g: 3.5,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ร้านข้าวมันไก่ทั่วไป",
            tags_th: "จานเดียว",
        },
        ThaiFoodTemplate {
            id: "jok_pork_egg",
            name_th: "โจ๊กหมูสับไม่ติดมันใส่ไข่ลวก",
            category: FoodCategory::SingleDish,
            default_unit_th: "ชาม",
            base_rice_scoops: 1.5,
            calories: 331, // 20*4 + 38*4 + 11*9 = 80 + 152 + 99 = 331
            protein_g: 20.0,
            carbs_g: 38.0,
            fat_g: 11.0,
            sodium_mg: 780,
            sugar_g: 1.5,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ร้านโจ๊กตลาดเช้า / 7-Eleven",
            tags_th: "มื้อเช้า ย่อยง่าย",
        },
        ThaiFoodTemplate {
            id: "noodle_clear_fishball",
            name_th: "ก๋วยเตี๋ยวเส้นหมี่น้ำใสลูกชิ้นปลาแท้ (ไม่เจียวกระเทียม)",
            category: FoodCategory::SingleDish,
            default_unit_th: "ชาม",
            base_rice_scoops: 1.5,
            calories: 325, // 23*4 + 42*4 + 7*9 = 92 + 168 + 63 = 323
            protein_g: 23.0,
            carbs_g: 42.0,
            fat_g: 7.0,
            sodium_mg: 1180,
            sugar_g: 3.5,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ร้านก๋วยเตี๋ยวลูกชิ้นปลาทั่วไป / สตรีทฟู้ด",
            tags_th: "ไขมันต่ำ เลี่ยงซดน้ำซุปหมดชาม",
        },
        ThaiFoodTemplate {
            id: "pad_thai_shrimp",
            name_th: "ผัดไทยกุ้งสด",
            category: FoodCategory::SingleDish,
            default_unit_th: "จาน",
            base_rice_scoops: 2.0,
            calories: 536, // 21*4 + 68*4 + 20*9 = 84 + 272 + 180 = 536
            protein_g: 21.0,
            carbs_g: 68.0,
            fat_g: 20.0,
            sodium_mg: 1120,
            sugar_g: 14.0,
            supports_cooking_mod: true,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ร้านผัดไทย / ตลาดนัด / ฟู้ดคอร์ท",
            tags_th: "เส้นจันท์ ระวังน้ำตาลในซอสผัดไทย",
        },
        ThaiFoodTemplate {
            id: "suki_nam_chicken",
            name_th: "สุกี้น้ำอกไก่/ทะเล (วุ้นเส้น 1 ทัพพี)",
            category: FoodCategory::SingleDish,
            default_unit_th: "ชาม",
            base_rice_scoops: 1.0,
            calories: 312, // 27*4 + 34*4 + 7.5*9 = 108 + 136 + 67.5 = 311.5
            protein_g: 27.0,
            carbs_g: 34.0,
            fat_g: 7.5,
            sodium_mg: 1080,
            sugar_g: 6.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ร้านอาหารตามสั่ง / ศูนย์อาหารห้าง / MK",
            tags_th: "เมนูคุมน้ำหนักยอดนิยม ขอน้ำจิ้มแยก",
        },
        ThaiFoodTemplate {
            id: "khao_kha_moo_lean",
            name_th: "ข้าวขาหมูเนื้อล้วน (สั่งไม่เอาหนัง ไม่ราดน้ำชุ่ม)",
            category: FoodCategory::SingleDish,
            default_unit_th: "จาน",
            base_rice_scoops: 2.0,
            calories: 515, // 30*4 + 56*4 + 19*9 = 120 + 224 + 171 = 515
            protein_g: 30.0,
            carbs_g: 56.0,
            fat_g: 19.0,
            sodium_mg: 1050,
            sugar_g: 7.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ร้านข้าวขาหมู / ฟู้ดคอร์ททั่วไป",
            tags_th: "เลือกสั่งเนื้อล้วนช่วยลดไขมันได้กว่า 200 แคล",
        },
        ThaiFoodTemplate {
            id: "brown_rice_plain",
            name_th: "ข้าวกล้อง / ข้าวไรซ์เบอร์รี่หุงสุก",
            category: FoodCategory::SingleDish,
            default_unit_th: "ทัพพี",
            base_rice_scoops: 1.0,
            calories: 84, // 2.2*4 + 17.5*4 + 0.6*9 = 8.8 + 70 + 5.4 = 84.2
            protein_g: 2.2,
            carbs_g: 17.5,
            fat_g: 0.6,
            sodium_mg: 5,
            sugar_g: 0.2,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "7-Eleven (ถ้วยพร้อมทาน) / ร้านข้าวแกงสุขภาพ",
            tags_th: "คาร์บเชิงซ้อน ดัชนีน้ำตาลต่ำ อิ่มนาน",
        },

        // ===== หมวด 2: ต้ม แกง ยำ ส้มตำ =====
        ThaiFoodTemplate {
            id: "kao_lao_chicken",
            name_th: "เกาเหลาไก่ฉีก/หมูชิ้นผักลวกเยอะ (ไม่เจียวกระเทียม)",
            category: FoodCategory::SoupAndSalad,
            default_unit_th: "ชาม",
            base_rice_scoops: 0.0,
            calories: 233, // 28*4 + 10*4 + 9*9 = 112 + 40 + 81 = 233
            protein_g: 28.0,
            carbs_g: 10.0,
            fat_g: 9.0,
            sodium_mg: 980,
            sugar_g: 3.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ร้านก๋วยเตี๋ยวทุกแห่ง / ตลาดโต้รุ่ง",
            tags_th: "คาร์บต่ำ โปรตีนสูง มื้อเย็นแนะนำอันดับ 1",
        },
        ThaiFoodTemplate {
            id: "kao_lao_pork_blood_ivy",
            name_th: "เกาเหลาเลือดหมูใบตำลึง (หมูชิ้นล้วน ไม่กระเทียมเจียว)",
            category: FoodCategory::SoupAndSalad,
            default_unit_th: "ชาม",
            base_rice_scoops: 0.0,
            calories: 215, // 26*4 + 7*4 + 9.2*9 = 104 + 28 + 82.8 = 214.8
            protein_g: 26.0,
            carbs_g: 7.0,
            fat_g: 9.2,
            sodium_mg: 940,
            sugar_g: 2.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ร้านต้มเลือดหมูตลาดเช้า / ฟู้ดคอร์ท",
            tags_th: "ธาตุเหล็กและโปรตีนสูง อิ่มสบายท้อง",
        },
        ThaiFoodTemplate {
            id: "tom_yum_fish_clear",
            name_th: "ต้มยำปลากะพง/ปลานิลน้ำใส",
            category: FoodCategory::SoupAndSalad,
            default_unit_th: "ถ้วย",
            base_rice_scoops: 0.0,
            calories: 148, // 24*4 + 8*4 + 2.2*9 = 96 + 32 + 19.8 = 147.8
            protein_g: 24.0,
            carbs_g: 8.0,
            fat_g: 2.2,
            sodium_mg: 920,
            sugar_g: 2.5,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ร้านอาหารตามสั่ง / ร้านข้าวแกงทั่วไป",
            tags_th: "แคลอรี่ต่ำมาก ไขมันต่ำ สมุนไพรช่วยเผาผลาญ",
        },
        ThaiFoodTemplate {
            id: "kaeng_liang_shrimp",
            name_th: "แกงเลียงผักรวมกุ้งสด",
            category: FoodCategory::SoupAndSalad,
            default_unit_th: "ถ้วย",
            base_rice_scoops: 0.0,
            calories: 145, // 18*4 + 12*4 + 2.8*9 = 72 + 48 + 25.2 = 145.2
            protein_g: 18.0,
            carbs_g: 12.0,
            fat_g: 2.8,
            sodium_mg: 780,
            sugar_g: 3.5,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ร้านข้าวแกง / ตลาดสด / ร้านอาหารไทย",
            tags_th: "ไร้กะทิ ไร้น้ำมัน ใยอาหารสูง",
        },
        ThaiFoodTemplate {
            id: "kaeng_som_shrimp_veg",
            name_th: "แกงส้มผักรวมกุ้งสด (ไม่ใส่ชะอมทอดน้ำมัน)",
            category: FoodCategory::SoupAndSalad,
            default_unit_th: "ถ้วย",
            base_rice_scoops: 0.0,
            calories: 138, // 17*4 + 13*4 + 2.0*9 = 68 + 52 + 18 = 138
            protein_g: 17.0,
            carbs_g: 13.0,
            fat_g: 2.0,
            sodium_mg: 890,
            sugar_g: 5.5,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ร้านข้าวแกงปักษ์ใต้ / ตลาดนัด",
            tags_th: "กับข้าวคุมน้ำหนักยอดนิยม แคลต่ำ",
        },
        ThaiFoodTemplate {
            id: "som_tum_thai",
            name_th: "ส้มตำไทย (สั่งหวานน้อย ไม่ใส่ผงชูรส)",
            category: FoodCategory::SoupAndSalad,
            default_unit_th: "จาน",
            base_rice_scoops: 0.0,
            calories: 146, // 4.5*4 + 24*4 + 3.5*9 = 18 + 96 + 31.5 = 145.5
            protein_g: 4.5,
            carbs_g: 24.0,
            fat_g: 3.5,
            sodium_mg: 1180,
            sugar_g: 13.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ร้านส้มตำ-ไก่ย่างทั่วไป / ตลาดนัด",
            tags_th: "แคลต่ำ แนะนำทานคู่อกไก่ย่างเพิ่มโปรตีน",
        },
        ThaiFoodTemplate {
            id: "gai_yang_breast",
            name_th: "อกไก่ย่างลอกหนัง",
            category: FoodCategory::SoupAndSalad,
            default_unit_th: "ชิ้นกลาง",
            base_rice_scoops: 0.0,
            calories: 189, // 34*4 + 3*4 + 4.5*9 = 136 + 12 + 40.5 = 188.5
            protein_g: 34.0,
            carbs_g: 3.0,
            fat_g: 4.5,
            sodium_mg: 540,
            sugar_g: 2.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ร้านไก่ย่างห้าดาว / ร้านส้มตำ / ตลาดสด",
            tags_th: "สุดยอดโปรตีนลีนหาซื้อง่ายทั่วไทย",
        },
        ThaiFoodTemplate {
            id: "tom_jued_tofu",
            name_th: "ต้มจืดเต้าหู้ไข่หมูสับผักกาดขาว",
            category: FoodCategory::SoupAndSalad,
            default_unit_th: "ถ้วย",
            base_rice_scoops: 0.0,
            calories: 186, // 16*4 + 8*4 + 10*9 = 64 + 32 + 90 = 186
            protein_g: 16.0,
            carbs_g: 8.0,
            fat_g: 10.0,
            sodium_mg: 780,
            sugar_g: 2.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ร้านข้าวแกงทั่วไป / 7-Eleven โซนซุปพร้อมอุ่น",
            tags_th: "สบายท้อง ผักเยอะ",
        },
        ThaiFoodTemplate {
            id: "larb_kai",
            name_th: "ลาบอกไก่สับ / ลาบหมูไม่ใส่หนัง",
            category: FoodCategory::SoupAndSalad,
            default_unit_th: "จาน",
            base_rice_scoops: 0.0,
            calories: 206, // 29*4 + 9*4 + 6*9 = 116 + 36 + 54 = 206
            protein_g: 29.0,
            carbs_g: 9.0,
            fat_g: 6.0,
            sodium_mg: 960,
            sugar_g: 2.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ร้านส้มตำ-อาหารอีสานทุกแห่ง",
            tags_th: "โปรตีนสูง ไร้น้ำมันผัด แซ่บไม่รู้สึกผิด",
        },
        ThaiFoodTemplate {
            id: "yum_tuna_herbs",
            name_th: "ยำทูน่าในน้ำแร่สมุนไพร (พริกขี้หนู หอมแดง ตะไคร้)",
            category: FoodCategory::SoupAndSalad,
            default_unit_th: "จาน",
            base_rice_scoops: 0.0,
            calories: 165, // 28*4 + 8*4 + 2.3*9 = 112 + 32 + 20.7 = 164.7
            protein_g: 28.0,
            carbs_g: 8.0,
            fat_g: 2.3,
            sodium_mg: 640,
            sugar_g: 3.5,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ซื้อทูน่ากระป๋องจาก 7-Eleven / Lotus's หรือร้านสลัดสุขภาพ",
            tags_th: "โปรตีนลีนจัดเต็ม แคลอรี่ต่ำมาก",
        },
        ThaiFoodTemplate {
            id: "green_curry_chicken",
            name_th: "แกงเขียวหวานไก่ (มีกะทิ • ตักเน้นเนื้อเลี่ยงน้ำแกง)",
            category: FoodCategory::SoupAndSalad,
            default_unit_th: "ถ้วย",
            base_rice_scoops: 0.0,
            calories: 287, // 18*4 + 11*4 + 19*9 = 72 + 44 + 171 = 287
            protein_g: 18.0,
            carbs_g: 11.0,
            fat_g: 19.0,
            sodium_mg: 940,
            sugar_g: 5.5,
            supports_cooking_mod: true,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ร้านข้าวแกงทั่วไป",
            tags_th: "แกงกะทิ เลี่ยงซดน้ำแกงช่วยลดไขมันอิ่มตัว",
        },
        ThaiFoodTemplate {
            id: "yum_woon_sen_seafood",
            name_th: "ยำวุ้นเส้นกุ้งหมึกสับ (ไม่ใส่หมูยอติดมัน)",
            category: FoodCategory::SoupAndSalad,
            default_unit_th: "จาน",
            base_rice_scoops: 1.0,
            calories: 240, // 19*4 + 32*4 + 4*9 = 76 + 128 + 36 = 240
            protein_g: 19.0,
            carbs_g: 32.0,
            fat_g: 4.0,
            sodium_mg: 1190,
            sugar_g: 8.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ร้านยำ / ร้านอาหารตามสั่ง / ตลาดนัด",
            tags_th: "ไขมันต่ำ ระวังโซเดียมในน้ำยำ",
        },

        // ===== หมวด 3: ร้านสะดวกซื้อ (7-Eleven / ซูเปอร์มาร์เก็ต) =====
        ThaiFoodTemplate {
            id: "711_chicken_breast",
            name_th: "อกไก่นุ่มพร้อมทาน",
            category: FoodCategory::Convenience711,
            default_unit_th: "ซอง (90g)",
            base_rice_scoops: 0.0,
            calories: 100, // 20*4 + 1.5*4 + 1.5*9 = 80 + 6 + 13.5 = 99.5
            protein_g: 20.0,
            carbs_g: 1.5,
            fat_g: 1.5,
            sodium_mg: 340,
            sugar_g: 1.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: Some("8850123001012"),
            where_to_buy_th: "7-Eleven ทุกสาขา / Lotus's Go Fresh / Tops Daily",
            tags_th: "7-Eleven โปรตีนล้วน โซเดียมต่ำ",
        },
        ThaiFoodTemplate {
            id: "711_soft_boiled_eggs",
            name_th: "ไข่ต้มยางมะตูม / ไข่ลวก (แพ็ก 2 ฟอง)",
            category: FoodCategory::Convenience711,
            default_unit_th: "แพ็ก 2 ฟอง",
            base_rice_scoops: 0.0,
            calories: 151, // 14*4 + 1.2*4 + 10*9 = 56 + 4.8 + 90 = 150.8
            protein_g: 14.0,
            carbs_g: 1.2,
            fat_g: 10.0,
            sodium_mg: 140,
            sugar_g: 0.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: Some("8850123001029"),
            where_to_buy_th: "7-Eleven ทุกสาขา / ร้านสะดวกซื้อทั่วไป",
            tags_th: "7-Eleven อิ่มนาน โปรตีนคุณภาพสูง",
        },
        ThaiFoodTemplate {
            id: "711_whey_milk",
            name_th: "นมไฮโปรตีนสูตรไม่เติมน้ำตาลทราย",
            category: FoodCategory::Convenience711,
            default_unit_th: "ขวด (350ml)",
            base_rice_scoops: 0.0,
            calories: 179, // 28*4 + 10*4 + 3*9 = 112 + 40 + 27 = 179
            protein_g: 28.0,
            carbs_g: 10.0,
            fat_g: 3.0,
            sodium_mg: 210,
            sugar_g: 6.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: Some("8850123001036"),
            where_to_buy_th: "7-Eleven โซนตู้แช่นม / ซูเปอร์มาร์เก็ตทุกแห่ง",
            tags_th: "7-Eleven เติมโปรตีนไวหลังออกกำลังกาย",
        },
        ThaiFoodTemplate {
            id: "711_soy_milk_unsweet",
            name_th: "น้ำเต้าหู้โทฟุซัง / นมถั่วเหลืองสูตรไม่หวาน",
            category: FoodCategory::Convenience711,
            default_unit_th: "ขวด",
            base_rice_scoops: 0.0,
            calories: 93, // 8*4 + 5*4 + 4.5*9 = 32 + 20 + 40.5 = 92.5
            protein_g: 8.0,
            carbs_g: 5.0,
            fat_g: 4.5,
            sodium_mg: 75,
            sugar_g: 1.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: Some("8850123001043"),
            where_to_buy_th: "7-Eleven / รถเข็นน้ำเต้าหู้ตอนเช้า-เย็น",
            tags_th: "7-Eleven น้ำตาลต่ำ รองท้องก่อนนอนได้",
        },
        ThaiFoodTemplate {
            id: "711_greek_yogurt",
            name_th: "กรีกโยเกิร์ตธรรมชาติ (ไขมันต่ำ น้ำตาลน้อย)",
            category: FoodCategory::Convenience711,
            default_unit_th: "ถ้วย",
            base_rice_scoops: 0.0,
            calories: 112, // 11*4 + 9*4 + 3.5*9 = 44 + 36 + 31.5 = 111.5
            protein_g: 11.0,
            carbs_g: 9.0,
            fat_g: 3.5,
            sodium_mg: 85,
            sugar_g: 6.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: Some("8850123001050"),
            where_to_buy_th: "7-Eleven / Tops / Lotus's / Big C",
            tags_th: "7-Eleven โพรไบโอติกส์ดีต่อลำไส้และระบบขับถ่าย",
        },
        ThaiFoodTemplate {
            id: "711_tuna_salad",
            name_th: "สลัดทูน่าในน้ำแร่ + ผักสด (ใช้น้ำสลัดใส)",
            category: FoodCategory::Convenience711,
            default_unit_th: "กล่อง",
            base_rice_scoops: 0.0,
            calories: 194, // 21*4 + 14*4 + 6*9 = 84 + 56 + 54 = 194
            protein_g: 21.0,
            carbs_g: 14.0,
            fat_g: 6.0,
            sodium_mg: 490,
            sugar_g: 5.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: Some("8850123001067"),
            where_to_buy_th: "7-Eleven / สลัดบาร์ซูเปอร์มาร์เก็ต",
            tags_th: "7-Eleven จานสุขภาพ 2:1:1",
        },
        ThaiFoodTemplate {
            id: "711_edamame",
            name_th: "ถั่วแระญี่ปุ่นต้มพร้อมทาน (ไม่โรยเกลือเพิ่ม)",
            category: FoodCategory::Convenience711,
            default_unit_th: "ถุง",
            base_rice_scoops: 0.0,
            calories: 122, // 11*4 + 10*4 + 4.2*9 = 44 + 40 + 37.8 = 121.8
            protein_g: 11.0,
            carbs_g: 10.0,
            fat_g: 4.2,
            sodium_mg: 160,
            sugar_g: 2.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: Some("8850123001081"),
            where_to_buy_th: "7-Eleven โซนตู้แช่แข็ง-แช่เย็น / ดองกิ / ซูเปอร์มาร์เก็ต",
            tags_th: "ของว่างโปรตีนพืชและใยอาหารสูง แก้ปากว่าง",
        },
        ThaiFoodTemplate {
            id: "711_sweet_potato",
            name_th: "มันหวานญี่ปุ่นเผาพร้อมทาน",
            category: FoodCategory::Convenience711,
            default_unit_th: "หัวกลาง (130g)",
            base_rice_scoops: 0.0,
            calories: 132, // 2*4 + 30*4 + 0.4*9 = 8 + 120 + 3.6 = 131.6
            protein_g: 2.0,
            carbs_g: 30.0,
            fat_g: 0.4,
            sodium_mg: 45,
            sugar_g: 8.5,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: Some("8850123001098"),
            where_to_buy_th: "7-Eleven / ดองกิ / Tops / ตลาดนัดสุขภาพ",
            tags_th: "คาร์บเชิงซ้อนแทนข้าวขาว อิ่มนาน",
        },
        ThaiFoodTemplate {
            id: "711_taro_baked_fish",
            name_th: "ปลาเส้นอบกรอบไม่ทอด (โปรตีนจากเนื้อปลา)",
            category: FoodCategory::Convenience711,
            default_unit_th: "ซองกลาง (30g)",
            base_rice_scoops: 0.0,
            calories: 100, // 12*4 + 12*4 + 0.5*9 = 48 + 48 + 4.5 = 100.5
            protein_g: 12.0,
            carbs_g: 12.0,
            fat_g: 0.5,
            sodium_mg: 520,
            sugar_g: 4.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: Some("8850123001104"),
            where_to_buy_th: "7-Eleven โซนขนมขบเคี้ยว / ร้านสะดวกซื้อทุกแห่ง",
            tags_th: "ขนมเคี้ยวเพลินไขมัน 0% แต่ควรดื่มน้ำตามเพราะมีโซเดียม",
        },

        // ===== หมวด 4: เครื่องดื่ม (รองรับปรับระดับความหวาน!) =====
        ThaiFoodTemplate {
            id: "americano_iced",
            name_th: "อเมริกาโน่เย็น / กาแฟดำ",
            category: FoodCategory::Beverage,
            default_unit_th: "แก้ว (16oz)",
            base_rice_scoops: 0.0,
            calories: 74, // 0.5*4 + 18*4 + 0 = 74 (สั่งหวาน 0% จะลดลงเหลือ ~6 แคลอัตโนมัติ!)
            protein_g: 0.5,
            carbs_g: 18.0,
            fat_g: 0.0,
            sodium_mg: 15,
            sugar_g: 17.0,
            supports_cooking_mod: false,
            is_sweet_drink: true,
            barcode: None,
            where_to_buy_th: "All Café (7-Eleven) / Café Amazon / พันธุ์ไทย / คาเฟ่ทุกแห่ง",
            tags_th: "สั่งไม่หวาน 0% เหลือไม่ถึง 10 แคลอรี่ ไม่หลุดช่วง IF",
        },
        ThaiFoodTemplate {
            id: "latte_lowfat",
            name_th: "ลาเต้เย็นนมไขมันต่ำ / นมโอ๊ต",
            category: FoodCategory::Beverage,
            default_unit_th: "แก้ว (16oz)",
            base_rice_scoops: 0.0,
            calories: 155, // 7*4 + 23*4 + 3.8*9 = 28 + 92 + 34.2 = 154.2
            protein_g: 7.0,
            carbs_g: 23.0,
            fat_g: 3.8,
            sodium_mg: 105,
            sugar_g: 15.0,
            supports_cooking_mod: false,
            is_sweet_drink: true,
            barcode: None,
            where_to_buy_th: "Starbucks / Café Amazon / All Café / ร้านกาแฟทั่วไป",
            tags_th: "สั่งไม่เติมไซรัป (หวาน 0%) เหลือเพียง ~95 แคลอรี่",
        },
        ThaiFoodTemplate {
            id: "thai_tea",
            name_th: "ชาไทยเย็นใส่นม",
            category: FoodCategory::Beverage,
            default_unit_th: "แก้ว (16oz)",
            base_rice_scoops: 0.0,
            calories: 290, // 4*4 + 46*4 + 10*9 = 16 + 184 + 90 = 290
            protein_g: 4.0,
            carbs_g: 46.0,
            fat_g: 10.0,
            sodium_mg: 95,
            sugar_g: 38.0,
            supports_cooking_mod: false,
            is_sweet_drink: true,
            barcode: None,
            where_to_buy_th: "ชาตรามือ / Café Amazon / ร้านน้ำชงทั่วไป",
            tags_th: "สั่งหวานน้อย 25% ช่วยตัดน้ำตาลได้กว่า 27 กรัม!",
        },
        ThaiFoodTemplate {
            id: "matcha_latte",
            name_th: "มัทฉะลาเต้นมสดเย็น",
            category: FoodCategory::Beverage,
            default_unit_th: "แก้ว (16oz)",
            base_rice_scoops: 0.0,
            calories: 217, // 6.5*4 + 32*4 + 7*9 = 26 + 128 + 63 = 217
            protein_g: 6.5,
            carbs_g: 32.0,
            fat_g: 7.0,
            sodium_mg: 105,
            sugar_g: 24.0,
            supports_cooking_mod: false,
            is_sweet_drink: true,
            barcode: None,
            where_to_buy_th: "คาเฟ่มัทฉะ / Café Amazon / All Café",
            tags_th: "สารต้านอนุมูลอิสระสูง แนะนำหวาน 0–25%",
        },
        ThaiFoodTemplate {
            id: "fresh_coconut_water",
            name_th: "น้ำมะพร้าวสดแท้ 100% (ไม่เติมน้ำเชื่อม)",
            category: FoodCategory::Beverage,
            default_unit_th: "ลูก / ขวด (300ml)",
            base_rice_scoops: 0.0,
            calories: 64, // 1*4 + 15*4 + 0 = 64
            protein_g: 1.0,
            carbs_g: 15.0,
            fat_g: 0.0,
            sodium_mg: 65,
            sugar_g: 13.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: Some("8850123001111"),
            where_to_buy_th: "ตลาดสด / รถเข็นผลไม้ / 7-Eleven โซนน้ำผลไม้แท้",
            tags_th: "เกลือแร่โพแทสเซียมสูง ช่วยลดอาการบวมโซเดียมได้ดีมาก",
        },
        ThaiFoodTemplate {
            id: "boba_milk_tea",
            name_th: "ชานมไข่มุก",
            category: FoodCategory::Beverage,
            default_unit_th: "แก้ว",
            base_rice_scoops: 0.0,
            calories: 363, // 3*4 + 64*4 + 10.5*9 = 12 + 256 + 94.5 = 362.5
            protein_g: 3.0,
            carbs_g: 64.0,
            fat_g: 10.5,
            sodium_mg: 110,
            sugar_g: 42.0,
            supports_cooking_mod: false,
            is_sweet_drink: true,
            barcode: None,
            where_to_buy_th: "ร้านชานมไข่มุกในห้าง / ตลาดนัด",
            tags_th: "เปลี่ยนเป็นบุกบราวน์ชูการ์ + หวาน 25% ช่วยลดแคลได้มาก",
        },

        // ===== หมวด 5: ผลไม้ & ของว่างโปรตีน =====
        ThaiFoodTemplate {
            id: "guava_fresh",
            name_th: "ฝรั่งสด (ไม่จิ้มพริกเกลือน้ำตาล)",
            category: FoodCategory::FruitAndSnack,
            default_unit_th: "ครึ่งลูกใหญ่",
            base_rice_scoops: 0.0,
            calories: 66, // 1.5*4 + 14*4 + 0.4*9 = 6 + 56 + 3.6 = 65.6
            protein_g: 1.5,
            carbs_g: 14.0,
            fat_g: 0.4,
            sodium_mg: 10,
            sugar_g: 8.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "รถเข็นผลไม้ทั่วไป / 7-Eleven / ซูเปอร์มาร์เก็ต",
            tags_th: "ผลไม้ลดน้ำหนักอันดับ 1 วิตามินซีสูง ใยอาหารแน่น",
        },
        ThaiFoodTemplate {
            id: "green_apple",
            name_th: "แอปเปิ้ลเขียว / แอปเปิ้ลฟูจิ",
            category: FoodCategory::FruitAndSnack,
            default_unit_th: "ผลกลาง",
            base_rice_scoops: 0.0,
            calories: 72, // 0.4*4 + 17*4 + 0.2*9 = 1.6 + 68 + 1.8 = 71.4
            protein_g: 0.4,
            carbs_g: 17.0,
            fat_g: 0.2,
            sodium_mg: 5,
            sugar_g: 12.5,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "7-Eleven (แบบหั่นชิ้นพร้อมทาน) / ตลาดสด / ห้างทั่วไป",
            tags_th: "เพกตินสูง ช่วยให้อิ่มท้องก่อนมื้อเย็น",
        },
        ThaiFoodTemplate {
            id: "dragon_fruit",
            name_th: "แก้วมังกรเนื้อขาว/เนื้อแดง",
            category: FoodCategory::FruitAndSnack,
            default_unit_th: "ครึ่งลูก (8 ชิ้นคำ)",
            base_rice_scoops: 0.0,
            calories: 64, // 1.2*4 + 14*4 + 0.4*9 = 4.8 + 56 + 3.6 = 64.4
            protein_g: 1.2,
            carbs_g: 14.0,
            fat_g: 0.4,
            sodium_mg: 5,
            sugar_g: 8.5,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ตลาดสด / รถเข็นผลไม้ / Tops / Lotus's",
            tags_th: "หวานน้อย กากใยสูง กระตุ้นการขับถ่าย",
        },
        ThaiFoodTemplate {
            id: "banana_namwa",
            name_th: "กล้วยน้ำว้าสุกห่ามพอดี",
            category: FoodCategory::FruitAndSnack,
            default_unit_th: "ผล",
            base_rice_scoops: 0.0,
            calories: 66, // 1.0*4 + 15*4 + 0.2*9 = 4 + 60 + 1.8 = 65.8
            protein_g: 1.0,
            carbs_g: 15.0,
            fat_g: 0.2,
            sodium_mg: 5,
            sugar_g: 9.5,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "ตลาดสด / 7-Eleven (กล้วยหอมเดี่ยว) / ร้านสะดวกซื้อ",
            tags_th: "เติมพลังงานสะอาดก่อนออกกำลังกาย 30 นาที",
        },
        ThaiFoodTemplate {
            id: "papaya_ripe",
            name_th: "มะละกอสุกหั่นชิ้น",
            category: FoodCategory::FruitAndSnack,
            default_unit_th: "ชุด (8 ชิ้นคำ)",
            base_rice_scoops: 0.0,
            calories: 63, // 0.8*4 + 14.5*4 + 0.2*9 = 3.2 + 58 + 1.8 = 63
            protein_g: 0.8,
            carbs_g: 14.5,
            fat_g: 0.2,
            sodium_mg: 10,
            sugar_g: 10.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: None,
            where_to_buy_th: "รถเข็นผลไม้ทุกย่าน / ตลาดสด",
            tags_th: "เอนไซม์ช่วยย่อยโปรตีนและขับถ่ายดี",
        },
        ThaiFoodTemplate {
            id: "almonds_roasted",
            name_th: "อัลมอนด์ / ถั่วรวมอบธรรมชาติ (ไม่คลุกเกลือ)",
            category: FoodCategory::FruitAndSnack,
            default_unit_th: "ซองเล็ก (25g)",
            base_rice_scoops: 0.0,
            calories: 148, // 5*4 + 5*4 + 12*9 = 20 + 20 + 108 = 148
            protein_g: 5.0,
            carbs_g: 5.0,
            fat_g: 12.0,
            sodium_mg: 5,
            sugar_g: 1.0,
            supports_cooking_mod: false,
            is_sweet_drink: false,
            barcode: Some("8850123001074"),
            where_to_buy_th: "7-Eleven โซนถั่วอบ / ซูเปอร์มาร์เก็ตทั่วไป",
            tags_th: "ไขมันดี HDL สูง ช่วยลดความอยากขนมหวานยามบ่าย",
        },
    ]
}
