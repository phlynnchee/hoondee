use crate::models::{AiAnalysisResponse, AnalyzedFoodItem};

/// ฟีเจอร์ 2 & ระบบวิเคราะห์ข้อความภาษาไทยในเครื่อง (ใช้ได้ทั้งจากเสียงพูดภาษาไทยและเป็นระบบสำรองความเร็วสูง)
pub fn parse_thai_meal_description(text: &str) -> AiAnalysisResponse {
    let cleaned = text.trim();
    let lower = cleaned.to_lowercase();

    let less_oil = cleaned.contains("ผัดน้ำ") || cleaned.contains("น้ำมันน้อย") || cleaned.contains("คลีน");
    let no_skin = cleaned.contains("ไม่เอาหนัง") || cleaned.contains("ลอกหนัง") || cleaned.contains("เนื้อล้วน");
    let zero_sweet = cleaned.contains("ไม่หวาน") || cleaned.contains("หวาน 0") || cleaned.contains("ดำ");
    let low_sweet = cleaned.contains("หวานน้อย") || cleaned.contains("หวาน 25") || cleaned.contains("หวาน 50");

    let mut items: Vec<AnalyzedFoodItem> = Vec::new();

    // ตรวจจับเมนูอาหารไทยยอดนิยมหลายรายการในประโยคเดียว
    let rules: &[(&[&str], &str, &str, f64, i32, f64, f64, f64, i32, f64)] = &[
        (&["กะเพราไก่", "กระเพราไก่"], "ผัดกะเพราอกไก่สับ", "จาน", 1.0, 310, 25.0, 12.0, 16.0, 920, 3.5),
        (&["กะเพราหมู", "กระเพราหมู"], "ผัดกะเพราหมูสับ", "จาน", 1.0, 390, 21.0, 12.0, 26.0, 980, 4.0),
        (&["ข้าวมันไก่"], "ข้าวมันไก่ต้ม", "จาน", 1.0, 560, 27.0, 58.0, 23.0, 920, 3.0),
        (&["โจ๊ก"], "โจ๊กหมูสับ", "ชาม", 1.0, 270, 14.0, 36.0, 7.0, 740, 1.5),
        (&["เกาเหลา"], "เกาเหลาเนื้อสัตว์ผักลวก", "ชาม", 1.0, 240, 27.0, 10.0, 9.0, 1050, 3.0),
        (&["ก๋วยเตี๋ยว", "บะหมี่", "เส้นเล็ก", "เส้นหมี่"], "ก๋วยเตี๋ยวน้ำใส", "ชาม", 1.0, 355, 22.0, 44.0, 9.0, 1250, 4.0),
        (&["ส้มตำ"], "ส้มตำไทย", "จาน", 1.0, 145, 4.5, 24.0, 3.5, 1320, 14.0),
        (&["ไก่ย่าง", "อกไก่"], "อกไก่ย่าง/อกไก่นุ่ม", "ชิ้น", 1.0, 165, 28.0, 2.0, 4.0, 440, 1.5),
        (&["สุกี้"], "สุกี้น้ำอกไก่ผักรวม", "ชาม", 1.0, 320, 26.0, 34.0, 7.5, 1100, 5.5),
        (&["ผัดไทย"], "ผัดไทยกุ้งสด", "จาน", 1.0, 540, 21.0, 67.0, 20.0, 1100, 14.0),
        (&["แกงเขียวหวาน"], "แกงเขียวหวานไก่", "ถ้วย", 1.0, 285, 18.0, 11.0, 19.0, 940, 5.5),
        (&["ต้มจืด", "แกงจืด"], "ต้มจืดเต้าหู้หมูสับ", "ถ้วย", 1.0, 185, 15.0, 8.0, 9.5, 760, 2.0),
        (&["ไข่ต้ม", "ไข่ลวก"], "ไข่ต้ม/ไข่ลวก", "ฟอง", 1.0, 75, 7.0, 0.6, 5.0, 65, 0.0),
        (&["ไข่ดาว"], "ไข่ดาว", "ฟอง", 1.0, 145, 7.0, 0.8, 12.5, 95, 0.0),
        (&["ไข่เจียว"], "ไข่เจียว", "ฟอง", 1.0, 210, 7.5, 1.5, 19.5, 220, 0.5),
        (&["อเมริกาโน่", "กาแฟดำ"], "อเมริกาโน่/กาแฟดำ", "แก้ว", 1.0, 60, 0.5, 14.0, 0.0, 15, 13.0),
        (&["ชาไทย", "ชานม"], "ชาไทย/ชานมเย็น", "แก้ว", 1.0, 290, 4.0, 46.0, 10.0, 95, 36.0),
        (&["มัทฉะ", "ชาเขียว"], "มัทฉะลาเต้เย็น", "แก้ว", 1.0, 215, 6.0, 31.0, 7.0, 100, 23.0),
        (&["น้ำเต้าหู้", "นมถั่วเหลือง"], "น้ำเต้าหู้/นมถั่วเหลือง", "แก้ว", 1.0, 120, 8.0, 11.0, 4.5, 75, 8.0),
        (&["นมโปรตีน", "เวย์"], "นมไฮโปรตีน", "ขวด", 1.0, 180, 28.0, 10.0, 3.0, 210, 6.0),
        (&["กล้วย"], "กล้วยน้ำว้า/กล้วยหอม", "ผล", 1.0, 85, 1.1, 20.0, 0.3, 5, 12.0),
        (&["ฝรั่ง"], "ฝรั่งสด", "ส่วน", 1.0, 60, 1.5, 14.0, 0.4, 10, 8.0),
    ];

    for (keywords, name, unit, amt, cal, pro, carb, fat, sod, sug) in rules {
        if keywords.iter().any(|k| lower.contains(k)) {
            let mut mult = detect_quantity_near(&lower, keywords[0]).unwrap_or(*amt);
            if mult <= 0.0 {
                mult = 1.0;
            }
            let mut c_cal = (*cal as f64) * mult;
            let mut c_fat = *fat * mult;
            let mut c_carb = *carb * mult;
            let mut c_sug = *sug * mult;
            let mut item_name = (*name).to_string();

            if less_oil && (name.contains("ผัด") || name.contains("กะเพรา")) {
                c_cal = (c_cal - 70.0).max(100.0);
                c_fat = (c_fat - 7.5).max(2.0);
                item_name.push_str(" (ผัดน้ำ/น้ำมันน้อย)");
            }
            if no_skin && name.contains("ข้าวมันไก่") {
                c_cal -= 85.0;
                c_fat = (c_fat - 9.0).max(8.0);
                item_name.push_str(" (ไม่เอาหนัง)");
            }
            if *unit == "แก้ว" {
                if zero_sweet {
                    let cut = c_sug * 0.92;
                    c_sug -= cut;
                    c_carb = (c_carb - cut).max(0.5);
                    c_cal = (c_cal - cut * 4.0).max(15.0);
                    item_name.push_str(" (ไม่หวาน 0%)");
                } else if low_sweet {
                    let cut = c_sug * 0.55;
                    c_sug -= cut;
                    c_carb = (c_carb - cut).max(2.0);
                    c_cal = (c_cal - cut * 4.0).max(35.0);
                    item_name.push_str(" (หวานน้อย)");
                }
            }

            items.push(AnalyzedFoodItem {
                name: item_name,
                portion_unit: (*unit).to_string(),
                portion_amount: mult,
                calories: c_cal.round() as i32,
                protein_g: ((*pro * mult) * 10.0).round() / 10.0,
                carbs_g: (c_carb * 10.0).round() / 10.0,
                fat_g: (c_fat * 10.0).round() / 10.0,
                sodium_mg: ((*sod as f64) * mult).round() as i32,
                sugar_g: (c_sug * 10.0).round() / 10.0,
            });
        }
    }

    // ตรวจสอบข้าวสวย/ข้าวกล้องแยกต่างหาก (หากไม่ใช่ข้าวมันไก่)
    if (lower.contains("ข้าวสวย") || lower.contains("ข้าวกล้อง") || lower.contains("ข้าว "))
        && !lower.contains("ข้าวมันไก่")
    {
        let scoops = detect_rice_scoops(&lower).unwrap_or(1.5);
        let rice_name = if lower.contains("ข้าวกล้อง") {
            "ข้าวกล้องหุงสุก"
        } else {
            "ข้าวสวยหอมมะลิ"
        };
        items.insert(
            0,
            AnalyzedFoodItem {
                name: rice_name.to_string(),
                portion_unit: "ทัพพี".to_string(),
                portion_amount: scoops,
                calories: (80.0 * scoops).round() as i32,
                protein_g: ((2.0 * scoops) * 10.0).round() / 10.0,
                carbs_g: ((18.0 * scoops) * 10.0).round() / 10.0,
                fat_g: ((0.4 * scoops) * 10.0).round() / 10.0,
                sodium_mg: 10,
                sugar_g: 0.2,
            },
        );
    } else if (lower.contains("ข้าวกะเพรา") || lower.contains("ข้าวกระเพรา"))
        && !items.iter().any(|i| i.name.contains("ข้าวสวย") || i.name.contains("ข้าวกล้อง"))
    {
        let scoops = detect_rice_scoops(&lower).unwrap_or(1.5);
        items.insert(
            0,
            AnalyzedFoodItem {
                name: "ข้าวสวยหอมมะลิ".to_string(),
                portion_unit: "ทัพพี".to_string(),
                portion_amount: scoops,
                calories: (80.0 * scoops).round() as i32,
                protein_g: ((2.0 * scoops) * 10.0).round() / 10.0,
                carbs_g: ((18.0 * scoops) * 10.0).round() / 10.0,
                fat_g: 0.5,
                sodium_mg: 10,
                sugar_g: 0.2,
            },
        );
    }

    if items.is_empty() {
        let fallback_title = if cleaned.is_empty() {
            "อาหารจานผสมมาตรฐานไทย"
        } else {
            cleaned
        };
        items.push(AnalyzedFoodItem {
            name: fallback_title.to_string(),
            portion_unit: "จาน".to_string(),
            portion_amount: 1.0,
            calories: 380,
            protein_g: 22.0,
            carbs_g: 42.0,
            fat_g: 13.0,
            sodium_mg: 780,
            sugar_g: 5.0,
        });
    }

    let total_sod: i32 = items.iter().map(|i| i.sodium_mg).sum();
    let total_pro: f64 = items.iter().map(|i| i.protein_g).sum();
    let tip = if total_sod >= 1100 {
        "มื้อนี้โซเดียมค่อนข้างสูง แนะนำดื่มน้ำเปล่าตาม 2 แก้วและเลี่ยงซดน้ำซุป/น้ำผัดหมดจาน เพื่อลดอาการบวมน้ำพรุ่งนี้เช้าครับ".to_string()
    } else if total_pro < 18.0 {
        "มื้อนี้โปรตีนยังค่อนข้างน้อย หากเพิ่มไข่ต้ม 1–2 ฟอง หรือนมถั่วเหลืองไม่หวาน จะช่วยให้อิ่มนานและรักษากล้ามเนื้อได้ดียิ่งขึ้นครับ".to_string()
    } else {
        "สัดส่วนโปรตีนและพลังงานในมื้อนี้สมดุลดีมาก! อย่าลืมทานผักสดหรือผลไม้หวานน้อยเสริมใยอาหารด้วยนะครับ".to_string()
    };

    let meal_title = if items.len() == 1 {
        items[0].name.clone()
    } else {
        items
            .iter()
            .take(3)
            .map(|i| i.name.as_str())
            .collect::<Vec<_>>()
            .join(" + ")
    };

    AiAnalysisResponse {
        meal_title,
        items,
        dietitian_tip: tip,
        engine_used: "ระบบวิเคราะห์โภชนาการอาหารไทยความเร็วสูง".to_string(),
        confidence_pct: 88,
    }
}

fn detect_rice_scoops(text: &str) -> Option<f64> {
    if text.contains("ครึ่งทัพพี") || text.contains("0.5 ทัพพี") {
        Some(0.5)
    } else if text.contains("1.5 ทัพพี") || text.contains("ทัพพีครึ่ง") {
        Some(1.5)
    } else if text.contains("1 ทัพพี") || text.contains("หนึ่งทัพพี") {
        Some(1.0)
    } else if text.contains("2 ทัพพี") || text.contains("สองทัพพี") {
        Some(2.0)
    } else if text.contains("3 ทัพพี") || text.contains("สามทัพพี") {
        Some(3.0)
    } else {
        None
    }
}

fn detect_quantity_near(text: &str, keyword: &str) -> Option<f64> {
    let idx = text.find(keyword)?;
    let tail: String = text[idx..].chars().take(18).collect();
    if tail.contains("2 ฟอง") || tail.contains("สองฟอง") || tail.contains("2 ชิ้น") || tail.contains("2 แก้ว") {
        Some(2.0)
    } else if tail.contains("3 ฟอง") || tail.contains("สามฟอง") {
        Some(3.0)
    } else if tail.contains("ครึ่ง") {
        Some(0.5)
    } else {
        None
    }
}
