use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NextMealSuggestion {
    pub title: String,
    pub portion_label: String,
    pub calories: i32,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    pub sodium_mg: i32,
    pub sugar_g: f64,
    pub where_to_find_th: String,
    pub reason_th: String,
}

/// ฟีเจอร์ 3: ผู้ช่วยนักกำหนดอาหารแนะนำ "มื้อถัดไปกินอะไรดี?" จากงบแคลอรี่ โปรตีน และโซเดียมที่เหลือจริงวันนี้
pub fn recommend_next_meals(
    remaining_kcal: i32,
    remaining_protein_g: f64,
    current_sodium_mg: i32,
    sodium_limit_mg: i32,
) -> Vec<NextMealSuggestion> {
    let high_sodium_today = current_sodium_mg > (sodium_limit_mg * 75 / 100);

    let candidates = vec![
        NextMealSuggestion {
            title: "เกาเหลาอกไก่ฉีกผักลวกเยอะ (ไม่เจียวกระเทียม)".to_string(),
            portion_label: "1 ชาม (เลี่ยงซดน้ำซุปหมดชาม)".to_string(),
            calories: 235,
            protein_g: 29.0,
            carbs_g: 11.0,
            fat_g: 7.5,
            sodium_mg: 680,
            sugar_g: 2.5,
            where_to_find_th: "ร้านก๋วยเตี๋ยวทั่วไป".to_string(),
            reason_th: "โปรตีนสูงมากและแคลอรี่ต่ำ เหมาะกับมื้อเย็นที่ต้องการเติมโปรตีนให้ถึงเป้าโดยไม่เกินงบ".to_string(),
        },
        NextMealSuggestion {
            title: "อกไก่นุ่ม 1 ซอง + ไข่ต้มยางมะตูม 2 ฟอง + ฝรั่งสด".to_string(),
            portion_label: "เซ็ตประหยัดเวลา จานสุขภาพ 2:1:1".to_string(),
            calories: 310,
            protein_g: 35.5,
            carbs_g: 16.5,
            fat_g: 12.0,
            sodium_mg: 490,
            sugar_g: 9.0,
            where_to_find_th: "ร้านสะดวกซื้อ 7-Eleven".to_string(),
            reason_th: "ให้โปรตีนสูงถึง 35.5 กรัม โซเดียมต่ำ ไม่ทำให้ตัวบวมน้ำในเช้าวันพรุ่งนี้".to_string(),
        },
        NextMealSuggestion {
            title: "ข้าวกะเพราอกไก่สับผัดน้ำ (ข้าว 1 ทัพพี) + ไข่ต้ม".to_string(),
            portion_label: "จานตามสั่งปรับสูตรลีน".to_string(),
            calories: 400,
            protein_g: 33.0,
            carbs_g: 35.0,
            fat_g: 13.0,
            sodium_mg: 890,
            sugar_g: 3.5,
            where_to_find_th: "ร้านอาหารตามสั่งทั่วไป".to_string(),
            reason_th: "อิ่มอยู่ท้องครบทั้งคาร์บและโปรตีน การสั่งผัดน้ำและลดข้าวเหลือ 1 ทัพพีช่วยประหยัดไปเกือบ 160 แคลอรี่".to_string(),
        },
        NextMealSuggestion {
            title: "สุกี้น้ำอกไก่ผักรวม (วุ้นเส้น 1 ทัพพี • น้ำจิ้ม 1 ช้อนโต๊ะ)".to_string(),
            portion_label: "1 ชามอิ่มสบายท้อง".to_string(),
            calories: 315,
            protein_g: 27.0,
            carbs_g: 33.0,
            fat_g: 7.0,
            sodium_mg: 790,
            sugar_g: 5.0,
            where_to_find_th: "ร้านตามสั่ง / ศูนย์อาหาร".to_string(),
            reason_th: "ได้ผักใบเขียวครบสัดส่วน 2:1:1 ช่วยให้อิ่มนานและระบบขับถ่ายดี".to_string(),
        },
        NextMealSuggestion {
            title: "น้ำเต้าหู้ไม่หวาน 1 ขวด + อัลมอนด์อบ 10 เม็ด".to_string(),
            portion_label: "มื้อเบาๆ รองท้องยามดึก".to_string(),
            calories: 165,
            protein_g: 10.5,
            carbs_g: 7.5,
            fat_g: 10.5,
            sodium_mg: 80,
            sugar_g: 1.5,
            where_to_find_th: "ร้านสะดวกซื้อ / รถเข็นน้ำเต้าหู้".to_string(),
            reason_th: "เหมาะสำหรับวันที่งบแคลอรี่เหลือน้อยแต่อยากทานอะไรอุ่นๆ ให้หลับสบายโดยโซเดียมต่ำมาก".to_string(),
        },
        NextMealSuggestion {
            title: "ปลานิลเผาเกลือ/นึ่งมะนาว + ข้าวกล้อง 1 ทัพพี + ผักสด".to_string(),
            portion_label: "1 ชุดสมดุลคลินิก".to_string(),
            calories: 365,
            protein_g: 36.0,
            carbs_g: 34.0,
            fat_g: 8.0,
            sodium_mg: 520,
            sugar_g: 2.0,
            where_to_find_th: "ตลาดเย็น / ร้านอาหารไทย".to_string(),
            reason_th: "โปรตีนย่อยง่าย ไขมันต่ำ และโซเดียมต่ำ เหมาะมากสำหรับวันที่ทานเค็มมาแล้วในมื้อก่อนหน้า".to_string(),
        },
    ];

    let budget = remaining_kcal.max(150);
    let mut scored: Vec<(i32, NextMealSuggestion)> = candidates
        .into_iter()
        .map(|mut c| {
            let mut score = 100;
            // ลงโทษหากเกินงบพลังงานที่เหลือมากเกินไป
            if c.calories > budget + 60 {
                score -= ((c.calories - budget) / 4).min(80);
            } else {
                // ให้คะแนนความใกล้เคียงงบอย่างพอดี
                score += 20 - ((budget - c.calories).abs() / 25).min(20);
            }

            // หากยังขาดโปรตีนเยอะ ให้คะแนนเมนูโปรตีนสูงพิเศษ
            if remaining_protein_g >= 25.0 && c.protein_g >= 28.0 {
                score += 28;
            }
            // หากวันนี้โซเดียมสูงแล้ว ให้คัดเมนูโซเดียมต่ำขึ้นก่อน
            if high_sodium_today {
                if c.sodium_mg <= 550 {
                    score += 35;
                    c.reason_th = format!("โซเดียมต่ำ ({} มก.) เหมาะกับวันนี้ที่คุณได้รับโซเดียมไปค่อนข้างสูงแล้ว • {}", c.sodium_mg, c.reason_th);
                } else if c.sodium_mg >= 850 {
                    score -= 25;
                }
            }
            (score, c)
        })
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0));
    scored.into_iter().take(3).map(|(_, item)| item).collect()
}
