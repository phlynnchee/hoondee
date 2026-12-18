use crate::nutrition::reconcile_macro_energy;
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

impl NextMealSuggestion {
    pub fn sanitized(mut self) -> Self {
        let (cal, p, c, f, sod, sug) = reconcile_macro_energy(
            self.calories,
            self.protein_g,
            self.carbs_g,
            self.fat_g,
            self.sodium_mg,
            self.sugar_g,
        );
        self.calories = cal;
        self.protein_g = p;
        self.carbs_g = c;
        self.fat_g = f;
        self.sodium_mg = sod;
        self.sugar_g = sug;
        self
    }
}

/// ฟีเจอร์ 3: ผู้ช่วยนักกำหนดอาหารแนะนำเมนูควบคุมน้ำหนัก + สถานที่ซื้อจริง ตามงบแคลอรี่ โปรตีน โซเดียม และพิกัดร้านที่ผู้ใช้เลือก
pub fn recommend_next_meals(
    remaining_kcal: i32,
    remaining_protein_g: f64,
    current_sodium_mg: i32,
    sodium_limit_mg: i32,
) -> Vec<NextMealSuggestion> {
    recommend_next_meals_filtered(
        remaining_kcal,
        remaining_protein_g,
        current_sodium_mg,
        sodium_limit_mg,
        "",
    )
}

pub fn recommend_next_meals_filtered(
    remaining_kcal: i32,
    remaining_protein_g: f64,
    current_sodium_mg: i32,
    sodium_limit_mg: i32,
    venue_or_keyword: &str,
) -> Vec<NextMealSuggestion> {
    let high_sodium_today = current_sodium_mg > (sodium_limit_mg * 75 / 100);
    let kw = venue_or_keyword.trim().to_lowercase();

    let candidates = vec![
        NextMealSuggestion {
            title: "อกไก่นุ่ม 1 ซอง + ไข่ต้มยางมะตูม 2 ฟอง + ฝรั่งสด 1 ถุง".to_string(),
            portion_label: "เซ็ตคุมน้ำหนักเร่งด่วน จานสุขภาพ 2:1:1".to_string(),
            calories: 317, // 35.5*4 + 16.7*4 + 11.9*9 = 142 + 66.8 + 107.1 = 315.9
            protein_g: 35.5,
            carbs_g: 16.7,
            fat_g: 11.9,
            sodium_mg: 490,
            sugar_g: 9.0,
            where_to_find_th: "7-Eleven ทุกสาขา (โซนตู้แช่อาหารพร้อมทาน + ตู้ผลไม้สด)".to_string(),
            reason_th: "โปรตีนสูงถึง 35.5 กรัม โซเดียมต่ำ หาซื้อได้ตลอด 24 ชม. ไม่ทำให้บวมน้ำเช้าวันพรุ่งนี้".to_string(),
        },
        NextMealSuggestion {
            title: "ข้าวไรซ์เบอร์รี่อกไก่ย่างน้ำจิ้มแจ่ว + น้ำเต้าหู้โทฟุซังไม่หวาน".to_string(),
            portion_label: "1 กล่อง + 1 ขวด (แยกจิ้มแจ่วครึ่งซอง)".to_string(),
            calories: 437, // 40*4 + 41*4 + 12.5*9 = 160 + 164 + 112.5 = 436.5
            protein_g: 40.0,
            carbs_g: 41.0,
            fat_g: 12.5,
            sodium_mg: 590,
            sugar_g: 4.5,
            where_to_find_th: "7-Eleven / Lotus's Go Fresh / Tops Daily".to_string(),
            reason_th: "อิ่มครบมื้อใหญ่ ได้โปรตีนถึง 40 กรัมและคาร์บเชิงซ้อนจากข้าวไรซ์เบอร์รี่".to_string(),
        },
        NextMealSuggestion {
            title: "เกาเหลาอกไก่ฉีก/หมูชิ้นผักลวกเยอะ (สั่งไม่ใส่กระเทียมเจียว)".to_string(),
            portion_label: "1 ชาม (เลี่ยงซดน้ำซุปหมดชาม)".to_string(),
            calories: 228, // 29*4 + 11*4 + 7.5*9 = 116 + 44 + 67.5 = 227.5
            protein_g: 29.0,
            carbs_g: 11.0,
            fat_g: 7.5,
            sodium_mg: 680,
            sugar_g: 2.5,
            where_to_find_th: "ร้านก๋วยเตี๋ยวทั่วไป / สตรีทฟู้ดหน้าออฟฟิศ / ตลาดโต้รุ่ง".to_string(),
            reason_th: "โปรตีนสูงและแคลอรี่ต่ำมาก เหมาะกับมื้อเย็นที่ต้องการคุมคาร์โบไฮเดรต".to_string(),
        },
        NextMealSuggestion {
            title: "ข้าวกะเพราอกไก่สับผัดน้ำ (ข้าว 1 ทัพพี) + ไข่ต้ม 1 ฟอง".to_string(),
            portion_label: "1 จานปรับสูตรลีนตามสั่ง".to_string(),
            calories: 396, // 34*4 + 31*4 + 15*9 = 136 + 124 + 135 = 395
            protein_g: 34.0,
            carbs_g: 31.0,
            fat_g: 15.0,
            sodium_mg: 890,
            sugar_g: 3.5,
            where_to_find_th: "ร้านอาหารตามสั่งทั่วไป / โรงอาหาร / ฟู้ดคอร์ท".to_string(),
            reason_th: "สั่งแม่ค้า 'ผัดน้ำไม่ใช้น้ำมัน + ข้าว 1 ทัพพี + เปลี่ยนไข่ดาวเป็นไข่ต้ม' ช่วยตัดพลังงานแฝงได้กว่า 210 แคลอรี่".to_string(),
        },
        NextMealSuggestion {
            title: "สุกี้น้ำอกไก่/กุ้งสดผักรวม (วุ้นเส้น 1 ทัพพี • ขอน้ำจิ้มแยก 1 ช้อนโต๊ะ)".to_string(),
            portion_label: "1 ชามอิ่มสบายท้อง".to_string(),
            calories: 303, // 27*4 + 33*4 + 7*9 = 108 + 132 + 63 = 303
            protein_g: 27.0,
            carbs_g: 33.0,
            fat_g: 7.0,
            sodium_mg: 790,
            sugar_g: 5.0,
            where_to_find_th: "ร้านอาหารตามสั่ง / ศูนย์อาหารห้าง (ฟู้ดคอร์ท) / MK สุกี้".to_string(),
            reason_th: "ได้ผักใบเขียวครบสัดส่วน 2:1:1 การแยกน้ำจิ้มช่วยลดทั้งน้ำตาลและโซเดียมลงครึ่งหนึ่ง".to_string(),
        },
        NextMealSuggestion {
            title: "อกไก่ย่างลอกหนัง 1 ชิ้น + ส้มตำไทยหวานน้อยไม่ชูรส + ข้าวเหนียวครึ่งทัพพี".to_string(),
            portion_label: "1 ชุดแซ่บลีน".to_string(),
            calories: 415, // 40*4 + 44*4 + 8.8*9 = 160 + 176 + 79.2 = 415.2
            protein_g: 40.0,
            carbs_g: 44.0,
            fat_g: 8.8,
            sodium_mg: 980,
            sugar_g: 12.0,
            where_to_find_th: "ร้านส้มตำ-ไก่ย่าง / ไก่ย่างห้าดาว / ตลาดนัดเย็น".to_string(),
            reason_th: "หายอยากของแซ่บโดยได้โปรตีนสูงถึง 40 กรัม เพียงลอกหนังไก่และจำกัดข้าวเหนียวครึ่งห่อ".to_string(),
        },
        NextMealSuggestion {
            title: "เมี่ยงปลานิลเผาเกลือ + ผักสดไม่อั้น + เส้นหมี่ขาว 1 จับ".to_string(),
            portion_label: "1 ชุดสำหรับ 1 คน".to_string(),
            calories: 320, // 35*4 + 27*4 + 8*9 = 140 + 108 + 72 = 320
            protein_g: 35.0,
            carbs_g: 27.0,
            fat_g: 8.0,
            sodium_mg: 520,
            sugar_g: 5.0,
            where_to_find_th: "ตลาดนัดเย็น / หน้าห้าง Lotus's - Big C / ร้านเมี่ยงปลาเผา".to_string(),
            reason_th: "โปรตีนย่อยง่าย ไร้น้ำมันทอด โซเดียมต่ำกว่าอาหารผัด เหมาะมากกับมื้อเย็น".to_string(),
        },
        NextMealSuggestion {
            title: "สลัดบาร์อกไก่ฉีก + ไข่ต้ม + ถั่วแระญี่ปุ่น (น้ำสลัดงาญี่ปุ่นใส 1 ช้อน)".to_string(),
            portion_label: "1 ชามสลัดสุขภาพ".to_string(),
            calories: 278, // 28*4 + 16*4 + 11.3*9 = 112 + 64 + 101.7 = 277.7
            protein_g: 28.0,
            carbs_g: 16.0,
            fat_g: 11.3,
            sodium_mg: 420,
            sugar_g: 5.5,
            where_to_find_th: "Tops / Gourmet Market / Lotus's / Big C / Sizzler / โอ้กะจู๋".to_string(),
            reason_th: "ไฟเบอร์และวิตามินสูง โซเดียมต่ำเพียง 420 มก. ช่วยกู้สมดุลในวันที่มื้อเที่ยงทานหนัก".to_string(),
        },
        NextMealSuggestion {
            title: "กรีกโยเกิร์ตธรรมชาติ 1 ถ้วย + ถั่วแระญี่ปุ่น 1 ถุง".to_string(),
            portion_label: "มื้อเบา/มื้อดึกคุมหิว".to_string(),
            calories: 234, // 22*4 + 19*4 + 7.7*9 = 88 + 76 + 69.3 = 233.3
            protein_g: 22.0,
            carbs_g: 19.0,
            fat_g: 7.7,
            sodium_mg: 245,
            sugar_g: 8.0,
            where_to_find_th: "7-Eleven / ซูเปอร์มาร์เก็ตในห้างทั่วไป".to_string(),
            reason_th: "เหมาะสำหรับมื้อดึกหรือวันที่งบแคลอรี่เหลือน้อย อิ่มท้องและได้โพรไบโอติกส์โดยโซเดียมต่ำมาก".to_string(),
        },
        NextMealSuggestion {
            title: "น้ำเต้าหู้ไม่หวานใส่เม็ดแมงลัก + ไข่ต้ม 1 ฟอง".to_string(),
            portion_label: "1 ถุง/ขวด + 1 ฟอง".to_string(),
            calories: 172, // 15*4 + 7*4 + 9.3*9 = 60 + 28 + 83.7 = 171.7
            protein_g: 15.0,
            carbs_g: 7.0,
            fat_g: 9.3,
            sodium_mg: 145,
            sugar_g: 1.5,
            where_to_find_th: "รถเข็นน้ำเต้าหู้หน้าปากซอย / ตลาดเช้า-เย็น / 7-Eleven".to_string(),
            reason_th: "แคลอรี่เพียง 172 แคล อุ่นท้อง หลับสบาย คาร์โบไฮเดรตและน้ำตาลต่ำมาก".to_string(),
        },
    ]
    .into_iter()
    .map(|c| c.sanitized())
    .collect::<Vec<_>>();

    let budget = remaining_kcal.max(150);
    let mut scored: Vec<(i32, NextMealSuggestion)> = candidates
        .into_iter()
        .map(|mut c| {
            let mut score = 100;

            if !kw.is_empty() {
                let hay = format!(
                    "{} {} {}",
                    c.title.to_lowercase(),
                    c.where_to_find_th.to_lowercase(),
                    c.portion_label.to_lowercase()
                );
                if hay.contains(&kw) {
                    score += 75;
                }
            }

            if c.calories > budget + 60 {
                score -= ((c.calories - budget) / 4).min(85);
            } else {
                score += 24 - ((budget - c.calories).abs() / 22).min(24);
            }

            if remaining_protein_g >= 24.0 && c.protein_g >= 28.0 {
                score += 30;
            }
            if high_sodium_today {
                if c.sodium_mg <= 550 {
                    score += 36;
                    c.reason_th = format!(
                        "โซเดียมต่ำ ({} มก.) เหมาะกับวันนี้ที่คุณได้รับโซเดียมค่อนข้างสูงแล้ว • {}",
                        c.sodium_mg, c.reason_th
                    );
                } else if c.sodium_mg >= 850 {
                    score -= 25;
                }
            }
            (score, c)
        })
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0));
    scored.into_iter().take(4).map(|(_, item)| item).collect()
}
