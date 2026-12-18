use crate::models::{ActivityLevel, AnalyzedFoodItem, Gender, PaceGoal, UserProfile};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BmiAssessment {
    pub bmi: f64,
    pub category_th: &'static str,
    pub advice_th: &'static str,
    pub tone: &'static str, // "mint" | "amber" | "coral" | "sky"
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClinicalNutritionPlan {
    pub bmi_assessment: BmiAssessment,
    pub waist_ratio: Option<f64>,
    pub waist_advice_th: Option<&'static str>,
    pub bmr_kcal: i32,
    pub tdee_kcal: i32,
    pub daily_calorie_target: i32,
    pub weekly_calorie_budget: i32,
    pub protein_target_g: i32,
    pub carbs_target_g: i32,
    pub fat_target_g: i32,
    pub water_target_glasses: u8,
    pub estimated_weeks: Option<u16>,
    pub guardrail_note_th: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeightTrendPoint {
    pub date: String,
    pub raw_weight_kg: f64,
    pub trend_weight_kg: f64,
    pub water_fluctuation_kg: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StreakSummary {
    pub active_streak_days: usize,
    pub freezes_used_recent: usize,
    pub freezes_remaining: usize,
    pub encouragement_th: String,
}

/// คำนวณดัชนีมวลกายตามเกณฑ์คนเอเชีย (Asian-Pacific / กรมอนามัย กระทรวงสาธารณสุข)
pub fn calculate_bmi_asian(weight_kg: f64, height_cm: f64) -> BmiAssessment {
    let h_m = (height_cm.max(100.0)) / 100.0;
    let bmi = ((weight_kg.max(25.0) / (h_m * h_m)) * 10.0).round() / 10.0;

    if bmi < 18.5 {
        BmiAssessment {
            bmi,
            category_th: "น้ำหนักน้อยกว่าเกณฑ์ (ผอม)",
            advice_th: "ไม่แนะนำให้ลดพลังงานลงอีก ควรเน้นเพิ่มโปรตีนและเวทเทรนนิ่งเพื่อเสริมสร้างมวลกล้ามเนื้อ",
            tone: "sky",
        }
    } else if bmi < 23.0 {
        BmiAssessment {
            bmi,
            category_th: "สมส่วน สุขภาพดี (เกณฑ์คนเอเชีย)",
            advice_th: "อยู่ในเกณฑ์มาตรฐานกรมอนามัย สามารถรักษาน้ำหนักหรือปรับสัดส่วนลีนไขมันเบาๆ ได้อย่างปลอดภัย",
            tone: "mint",
        }
    } else if bmi < 25.0 {
        BmiAssessment {
            bmi,
            category_th: "น้ำหนักเริ่มเกิน (ท้วม • เกณฑ์คนเอเชีย)",
            advice_th: "การลดน้ำหนักลง 5–7% และจัดจานสุขภาพ 2:1:1 จะช่วยลดความเสี่ยงเบาหวานและไขมันในเลือดได้ชัดเจน",
            tone: "amber",
        }
    } else if bmi < 30.0 {
        BmiAssessment {
            bmi,
            category_th: "ภาวะอ้วนระดับ 1 (เกณฑ์คนเอเชีย)",
            advice_th: "แนะนำลดพลังงานวันละ 400–500 แคลอรี่ควบคู่กับโปรตีนที่เพียงพอ เพื่อลดไขมันโดยไม่เสียกล้ามเนื้อ",
            tone: "amber",
        }
    } else {
        BmiAssessment {
            bmi,
            category_th: "ภาวะอ้วนระดับ 2 (ควรดูแลใกล้ชิด)",
            advice_th: "เน้นลดอย่างค่อยเป็นค่อยไปสัปดาห์ละ 0.5–0.8 กก. เลี่ยงการอดอาหารหักโหม หากมีโรคประจำตัวควรปรึกษาแพทย์ร่วมด้วย",
            tone: "coral",
        }
    }
}

pub fn assess_waist_to_height(waist_cm: Option<f64>, height_cm: f64) -> (Option<f64>, Option<&'static str>) {
    if let Some(w) = waist_cm {
        if w > 30.0 && height_cm > 100.0 {
            let ratio = ((w / height_cm) * 100.0).round() / 100.0;
            let advice = if ratio < 0.50 {
                "สัดส่วนรอบเอวต่อส่วนสูงอยู่ในเกณฑ์ปลอดภัย (< 0.50) ความเสี่ยงไขมันช่องท้องต่ำ"
            } else {
                "สัดส่วนรอบเอวเกินครึ่งหนึ่งของส่วนสูง (≥ 0.50) แนะนำลดน้ำตาล เครื่องดื่มหวาน และของทอดเพื่อลดไขมันช่องท้อง"
            };
            return (Some(ratio), Some(advice));
        }
    }
    (None, None)
}

/// สมการ Mifflin-St Jeor มาตรฐานนักกำหนดอาหารคลินิก
pub fn calculate_bmr_mifflin(gender: Gender, weight_kg: f64, height_cm: f64, age_years: u8) -> f64 {
    let base = (10.0 * weight_kg) + (6.25 * height_cm) - (5.0 * (age_years as f64));
    match gender {
        Gender::Male => base + 5.0,
        Gender::Female => base - 161.0,
    }
}

pub fn calculate_clinical_plan(
    gender: Gender,
    age_years: u8,
    height_cm: f64,
    current_weight_kg: f64,
    target_weight_kg: f64,
    waist_cm: Option<f64>,
    activity_level: ActivityLevel,
    pace_goal: PaceGoal,
) -> ClinicalNutritionPlan {
    let bmi_assessment = calculate_bmi_asian(current_weight_kg, height_cm);
    let (waist_ratio, waist_advice_th) = assess_waist_to_height(waist_cm, height_cm);

    let bmr_f = calculate_bmr_mifflin(gender, current_weight_kg, height_cm, age_years).max(950.0);
    let tdee_f = bmr_f * activity_level.multiplier();

    let bmr_kcal = bmr_f.round() as i32;
    let tdee_kcal = tdee_f.round() as i32;

    let clinical_floor = match gender {
        Gender::Female => 1200,
        Gender::Male => 1500,
    };
    let safe_floor = bmr_kcal.max(clinical_floor);

    let mut guardrail_note_th = None;
    let daily_calorie_target = if target_weight_kg >= current_weight_kg || bmi_assessment.bmi < 18.5 {
        if bmi_assessment.bmi < 18.5 {
            guardrail_note_th = Some(
                "ระบบป้องกันความปลอดภัย: ดัชนีมวลกายต่ำกว่า 18.5 จึงตั้งเป้าหมายเท่ากับพลังงานที่ใช้จริงเพื่อสุขภาพที่แข็งแรง".to_string(),
            );
        }
        tdee_kcal.max(clinical_floor)
    } else {
        let raw_target = tdee_kcal - pace_goal.deficit_kcal();
        if raw_target < safe_floor {
            guardrail_note_th = Some(format!(
                "ระบบป้องกันระบบเผาผลาญพัง: ปรับเป้าหมายไม่ให้ต่ำกว่าพลังงานพื้นฐานและเกณฑ์ขั้นต่ำปลอดภัย ({} แคลอรี่/วัน)",
                safe_floor
            ));
            safe_floor.min(tdee_kcal)
        } else {
            raw_target
        }
    };

    // คำนวณโปรตีนโดยอิงน้ำหนักเป้าหมายที่ปรับสมดุล (1.65 กรัม/กก.) แต่ไม่เกิน 35% ของพลังงานรวมเพื่อให้คาร์บและไขมันสมดุลพอดีกับงบแคลอรี่
    let h_m = height_cm / 100.0;
    let ideal_weight = 21.5 * h_m * h_m;
    let ref_weight = target_weight_kg
        .max(ideal_weight * 0.9)
        .min(current_weight_kg);
    let max_pro_from_budget = (((daily_calorie_target as f64) * 0.35) / 4.0).floor() as i32;
    let protein_target_g = ((ref_weight * 1.65).round() as i32)
        .clamp(60, 190)
        .min(max_pro_from_budget.max(60));

    // ไขมันดีประมาณ 26–27% ของพลังงานรวม (ขั้นต่ำ 35g เพื่อสมดุลฮอร์โมน แต่ไม่ล้นงบพลังงาน)
    let max_fat_from_budget = (((daily_calorie_target - protein_target_g * 4 - 240).max(270) as f64) / 9.0).floor() as i32;
    let fat_kcal = (daily_calorie_target as f64) * 0.27;
    let fat_target_g = ((fat_kcal / 9.0).round() as i32)
        .max(35)
        .min(max_fat_from_budget.max(30));

    let remaining_kcal = (daily_calorie_target - (protein_target_g * 4) - (fat_target_g * 9)).max(0);
    let carbs_target_g = ((remaining_kcal as f64) / 4.0).round() as i32;

    // น้ำดื่ม ~33 มล./กก. (1 แก้ว = 250 มล.)
    let water_target_glasses = (((current_weight_kg * 33.0) / 250.0).round() as u8).clamp(7, 14);

    let actual_deficit = (tdee_kcal - daily_calorie_target).max(0);
    let kg_to_lose = (current_weight_kg - target_weight_kg).max(0.0);
    let estimated_weeks = if kg_to_lose > 0.1 && actual_deficit >= 150 {
        // ไขมัน 1 กก. ≈ 7,700 แคลอรี่
        let total_kcal_needed = kg_to_lose * 7700.0;
        let weeks = (total_kcal_needed / ((actual_deficit as f64) * 7.0)).ceil() as u16;
        Some(weeks.clamp(1, 260))
    } else {
        None
    };

    ClinicalNutritionPlan {
        bmi_assessment,
        waist_ratio,
        waist_advice_th,
        bmr_kcal,
        tdee_kcal,
        daily_calorie_target,
        weekly_calorie_budget: daily_calorie_target * 7,
        protein_target_g,
        carbs_target_g,
        fat_target_g,
        water_target_glasses,
        estimated_weeks,
        guardrail_note_th,
    }
}

pub fn apply_plan_to_profile(profile: &mut UserProfile) -> ClinicalNutritionPlan {
    let plan = calculate_clinical_plan(
        profile.gender,
        profile.age_years,
        profile.height_cm,
        profile.current_weight_kg,
        profile.target_weight_kg,
        profile.waist_cm,
        profile.activity_level,
        profile.pace_goal,
    );
    profile.daily_calorie_target = plan.daily_calorie_target;
    profile.protein_target_g = plan.protein_target_g;
    profile.carbs_target_g = plan.carbs_target_g;
    profile.fat_target_g = plan.fat_target_g;
    profile.water_target_glasses = plan.water_target_glasses;
    profile.sodium_limit_mg = 2000;
    profile.sugar_limit_g = if plan.daily_calorie_target >= 1800 { 30 } else { 24 };
    plan
}

/// คำนวณเส้นแนวโน้มน้ำหนักจริง 7 วัน ด้วย Exponentially Weighted Moving Average (alpha = 0.2)
pub fn compute_ewma_weight_trend(points: &[(String, f64)]) -> Vec<WeightTrendPoint> {
    if points.is_empty() {
        return Vec::new();
    }
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));

    let alpha = 0.22;
    let mut prev_trend = sorted[0].1;
    let mut out = Vec::with_capacity(sorted.len());

    for (idx, (date, raw)) in sorted.into_iter().enumerate() {
        let trend = if idx == 0 {
            raw
        } else {
            (alpha * raw) + ((1.0 - alpha) * prev_trend)
        };
        prev_trend = trend;
        let trend_rounded = (trend * 100.0).round() / 100.0;
        let diff = ((raw - trend_rounded) * 100.0).round() / 100.0;
        out.push(WeightTrendPoint {
            date,
            raw_weight_kg: raw,
            trend_weight_kg: trend_rounded,
            water_fluctuation_kg: diff,
        });
    }
    out
}

/// คำนวณวันสะสมต่อเนื่องแบบอ่อนโยน มี "วันพักฟรี (Streak Freeze)" ไม่ให้ผู้ใช้ท้อเมื่อหลุดบันทึก
pub fn compute_gentle_streak(logged_dates: &[String], today_ymd: &str, max_freezes: usize) -> StreakSummary {
    use std::collections::BTreeSet;
    let set: BTreeSet<String> = logged_dates.iter().cloned().collect();
    if set.is_empty() {
        return StreakSummary {
            active_streak_days: 0,
            freezes_used_recent: 0,
            freezes_remaining: max_freezes,
            encouragement_th: "เริ่มบันทึกมื้อแรกวันนี้ เพื่อเปิดสถิติความสม่ำเสมอแบบไม่กดดันกันครับ!".to_string(),
        };
    }

    let mut current = parse_ymd_to_days(today_ymd).unwrap_or(20000);
    let mut active_days = 0usize;
    let mut freezes_used = 0usize;

    // หากวันนี้เพิ่งเช้าและยังไม่ได้บันทึก ไม่ตัดสิทธิ์วันพักฟรีของเมื่อวาน
    let today_logged = set.contains(today_ymd);
    if !today_logged {
        current -= 1;
    }

    loop {
        let ymd = days_to_ymd(current);
        if set.contains(&ymd) {
            active_days += 1;
            current -= 1;
        } else if freezes_used < max_freezes {
            // อนุญาตให้ใช้วันพักฟรีข้ามวันที่หลุดได้ (รวมถึงกรณีเมื่อวานหลุดและเช้านี้ยังไม่ได้บันทึก) หากวันก่อนหน้านั้นมีการบันทึกจริง
            let prev_ymd = days_to_ymd(current - 1);
            if set.contains(&prev_ymd) {
                freezes_used += 1;
                current -= 1;
            } else {
                break;
            }
        } else {
            break;
        }
    }

    let freezes_remaining = max_freezes.saturating_sub(freezes_used);
    let encouragement_th = if active_days >= 7 {
        format!("ยอดเยี่ยมมาก! คุณดูแลตัวเองต่อเนื่อง {} วันแล้ว ความสม่ำเสมอสำคัญกว่าความสมบูรณ์แบบครับ", active_days)
    } else if active_days > 0 {
        format!(
            "สะสมความสม่ำเสมอ {} วันแล้ว (มีวันพักฟรีสำรองอีก {} วัน ไม่ต้องกลัวหลุดครับ)",
            active_days, freezes_remaining
        )
    } else {
        "กลับมาเริ่มใหม่ได้เสมอ! บันทึกมื้อนี้เพื่อเดินหน้าต่อแบบสบายใจครับ".to_string()
    };

    StreakSummary {
        active_streak_days: active_days,
        freezes_used_recent: freezes_used,
        freezes_remaining,
        encouragement_th,
    }
}

/// แปลง YYYY-MM-DD เป็นจำนวนวันนับจาก 1970-01-01 (Howard Hinnant civil calendar algorithm)
pub fn parse_ymd_to_days(ymd: &str) -> Option<i64> {
    let parts: Vec<&str> = ymd.split('-').collect();
    if parts.len() != 3 {
        return None;
    }
    let y: i64 = parts[0].parse().ok()?;
    let m: i64 = parts[1].parse().ok()?;
    let d: i64 = parts[2].parse().ok()?;
    let y_adj = y - if m <= 2 { 1 } else { 0 };
    let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
    let yoe = y_adj - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146097 + doe - 719468)
}

pub fn days_to_ymd(days: i64) -> String {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    format!("{:04}-{:02}-{:02}", year, m, d)
}

/// ตรวจสอบและปรับสมดุลตัวเลขโภชนาการตามกฎ Atwater (4*โปรตีน + 4*คาร์บ + 9*ไขมัน ≈ แคลอรี่) และ น้ำตาล <= คาร์โบไฮเดรต เสมอ
pub fn reconcile_macro_energy(
    calories: i32,
    protein_g: f64,
    carbs_g: f64,
    fat_g: f64,
    sodium_mg: i32,
    sugar_g: f64,
) -> (i32, f64, f64, f64, i32, f64) {
    let p = ((protein_g.max(0.0)) * 10.0).round() / 10.0;
    let c = ((carbs_g.max(0.0)) * 10.0).round() / 10.0;
    let f = ((fat_g.max(0.0)) * 10.0).round() / 10.0;
    let sug = ((sugar_g.max(0.0).min(c)) * 10.0).round() / 10.0;
    let sod = sodium_mg.max(0);

    let atwater = (p * 4.0 + c * 4.0 + f * 9.0).round() as i32;
    let cal_clean = calories.max(0);
    let final_cal = if atwater == 0 {
        cal_clean
    } else {
        let diff = (cal_clean - atwater).abs();
        let tol = 18.max(((atwater as f64) * 0.10).round() as i32);
        if cal_clean == 0 || diff > tol {
            atwater
        } else {
            cal_clean
        }
    };

    (final_cal, p, c, f, sod, sug)
}

pub fn reconcile_food_item_macros(mut item: AnalyzedFoodItem) -> AnalyzedFoodItem {
    let (cal, p, c, f, sod, sug) = reconcile_macro_energy(
        item.calories,
        item.protein_g,
        item.carbs_g,
        item.fat_g,
        item.sodium_mg,
        item.sugar_g,
    );
    item.calories = cal;
    item.protein_g = p;
    item.carbs_g = c;
    item.fat_g = f;
    item.sodium_mg = sod;
    item.sugar_g = sug;
    item.portion_amount = ((item.portion_amount.max(0.1)) * 10.0).round() / 10.0;
    item
}

pub fn daily_dietitian_tips() -> &'static [&'static str] {
    &[
        "ทริคนักกำหนดอาหาร: เริ่มมื้ออาหารด้วยผักและโปรตีนก่อนข้าวเสมอ ช่วยชะลอการดูดซึมน้ำตาลและอิ่มเร็วขึ้นถึง 25%",
        "ทริคนักกำหนดอาหาร: หากเช้าวันนี้น้ำหนักขึ้น 0.5–1 กก. หลังทานส้มตำหรือก๋วยเตี๋ยว นั่นคือ 'น้ำหนักน้ำจากโซเดียม' ไม่ใช่ไขมันจริง ดื่มน้ำเปล่าเพิ่มจะยุบเองใน 1–2 วันครับ",
        "ทริคนักกำหนดอาหาร: สั่งอาหารตามสั่งแบบ 'ผัดน้ำ/น้ำมันน้อย + ข้าว 1 ทัพพี + เพิ่มไข่ต้ม' ช่วยลดแคลอรี่แฝงได้ถึง 150–220 แคลอรี่ต่อจาน",
        "ทริคนักกำหนดอาหาร: เครื่องดื่มชงหวานปกติ 1 แก้ว มีน้ำตาลเฉลี่ย 8–12 ช้อนชา การลดเหลือ 'หวาน 25% หรือไม่หวาน' คือทางลัดลดไขมันหน้าท้องที่เห็นผลไวที่สุด",
        "ทริคนักกำหนดอาหาร: โปรตีนช่วยรักษากล้ามเนื้อและเผาผลาญพลังงานระหว่างย่อยสูงกว่าไขมันถึง 8 เท่า พยายามกระจายโปรตีนให้ครบทุกมื้อนะครับ",
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_asian_bmi_cutoffs() {
        let normal = calculate_bmi_asian(58.0, 165.0);
        assert!(normal.bmi >= 18.5 && normal.bmi < 23.0);
        assert_eq!(normal.tone, "mint");

        let overweight = calculate_bmi_asian(65.0, 165.0);
        assert!(overweight.bmi >= 23.0 && overweight.bmi < 25.0);
    }

    #[test]
    fn test_mifflin_and_safety_guardrails() {
        // ทดสอบผู้หญิงตัวเล็ก ต้องไม่ถูกกดแคลอรี่ต่ำกว่า 1,200 แคลอรี่
        let plan = calculate_clinical_plan(
            Gender::Female,
            35,
            152.0,
            52.0,
            46.0,
            Some(74.0),
            ActivityLevel::Sedentary,
            PaceGoal::Focused,
        );
        assert!(plan.daily_calorie_target >= 1200);
        assert!(plan.guardrail_note_th.is_some());
    }

    #[test]
    fn test_ewma_smoothing_dampens_sodium_spike() {
        let data = vec![
            ("2026-12-10".to_string(), 70.0),
            ("2026-12-11".to_string(), 69.8),
            ("2026-12-12".to_string(), 70.9), // พุ่งจากโซเดียมบวมน้ำ
            ("2026-12-13".to_string(), 69.6),
        ];
        let trend = compute_ewma_weight_trend(&data);
        assert_eq!(trend.len(), 4);
        // วันที่บวมน้ำ เส้นแนวโน้มต้องไม่พุ่งไปถึง 70.9
        assert!(trend[2].trend_weight_kg < 70.3);
        assert!(trend[2].water_fluctuation_kg > 0.5);
    }

    #[test]
    fn test_gentle_streak_with_freeze() {
        let dates = vec![
            "2026-12-12".to_string(),
            "2026-12-13".to_string(),
            // 2026-12-14 หลุด 1 วัน (ใช้วันพักฟรี)
            "2026-12-15".to_string(),
            "2026-12-16".to_string(),
        ];
        let summary = compute_gentle_streak(&dates, "2026-12-16", 2);
        assert_eq!(summary.active_streak_days, 4);
        assert_eq!(summary.freezes_used_recent, 1);
    }
}
