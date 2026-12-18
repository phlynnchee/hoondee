use hoondee_shared::*;
use std::collections::HashSet;

#[test]
fn repro_1_cooking_mod_clamp_maintains_atwater_energy() {
    let low_fat_stir = ThaiFoodTemplate {
        id: "test_low_fat",
        name_th: "ผัดผักอกไก่ไขมันต่ำ",
        category: FoodCategory::SingleDish,
        default_unit_th: "จาน",
        base_rice_scoops: 1.0,
        calories: 220,
        protein_g: 22.0,
        carbs_g: 24.0,
        fat_g: 4.0,
        sodium_mg: 500,
        sugar_g: 3.0,
        supports_cooking_mod: true,
        is_sweet_drink: false,
        barcode: None,
        where_to_buy_th: "ร้านอาหารตามสั่งทั่วไป",
        tags_th: "ทดสอบ",
    };

    let res = customize_thai_food(
        &low_fat_stir,
        1.0,
        CookingMod::WaterStirFryOrLessOil,
        ProteinAddon::None,
        SweetnessLevel::Normal100,
        1.0,
    );

    let macro_kcal = (res.protein_g * 4.0 + res.carbs_g * 4.0 + res.fat_g * 9.0).round() as i32;
    let diff = (res.calories - macro_kcal).abs();
    assert!(
        diff <= 5,
        "Atwater mismatch! calories={} but 4P+4C+9F={} (diff={})",
        res.calories,
        macro_kcal,
        diff
    );
}

#[test]
fn repro_2_clinical_plan_macro_targets_match_calorie_budget_across_all_profiles() {
    let genders = [Gender::Female, Gender::Male];
    let ages = [20u8, 35, 55, 70];
    let bodies = [
        (148.0, 48.0, 45.0),
        (155.0, 82.0, 68.0),
        (165.0, 72.0, 60.0),
        (178.0, 115.0, 92.0),
    ];
    let paces = [PaceGoal::Gentle, PaceGoal::Balanced, PaceGoal::Focused];

    for g in genders {
        for age in ages {
            for (h, cw, tw) in bodies {
                for pace in paces {
                    let plan = calculate_clinical_plan(
                        g,
                        age,
                        h,
                        cw,
                        tw,
                        Some(84.0),
                        ActivityLevel::Sedentary,
                        pace,
                    );
                    let macro_sum =
                        plan.protein_target_g * 4 + plan.carbs_target_g * 4 + plan.fat_target_g * 9;
                    let diff = (macro_sum - plan.daily_calorie_target).abs();
                    assert!(
                        diff <= 8,
                        "Macro sum ({}) != daily_calorie_target ({}) for {:?} age={} h={} cw={}",
                        macro_sum,
                        plan.daily_calorie_target,
                        g,
                        age,
                        h,
                        cw
                    );
                }
            }
        }
    }
}

#[test]
fn repro_3_voice_parser_khao_man_kai_respects_1_scoop_and_no_double_rice() {
    let parsed = parse_thai_meal_description("ข้าวมันไก่ไม่เอาหนัง ข้าว 1 ทัพพี");
    let total_carbs: f64 = parsed.items.iter().map(|i| i.carbs_g).sum();
    assert!(
        (25.0..=40.0).contains(&total_carbs),
        "Expected ~1 scoop carbs (25..=40g), got {}g",
        total_carbs
    );

    let jok = parse_thai_meal_description("โจ๊กหมู ข้าว 1 ทัพพี");
    assert_eq!(jok.items.len(), 1, "Jok should not double-insert steamed rice");
}

#[test]
fn repro_4_gentle_streak_preserves_streak_across_yesterday_gap_using_freeze() {
    let dates = vec!["2026-12-15".to_string(), "2026-12-16".to_string()];
    let streak = compute_gentle_streak(&dates, "2026-12-18", 2);
    assert_eq!(streak.active_streak_days, 2);
    assert_eq!(streak.freezes_used_recent, 1);
}

#[test]
fn repro_5_default_user_profile_matches_clinical_calculator() {
    let def = UserProfile::default();
    let plan = calculate_clinical_plan(
        def.gender,
        def.age_years,
        def.height_cm,
        def.current_weight_kg,
        def.target_weight_kg,
        def.waist_cm,
        def.activity_level,
        def.pace_goal,
    );
    assert_eq!(def.daily_calorie_target, plan.daily_calorie_target);
    assert_eq!(def.protein_target_g, plan.protein_target_g);
    assert_eq!(def.carbs_target_g, plan.carbs_target_g);
    assert_eq!(def.fat_target_g, plan.fat_target_g);
}

#[test]
fn audit_all_catalog_items_have_venues_and_valid_atwater_macros() {
    let catalog = thai_food_catalog();
    assert!(
        catalog.len() >= 45,
        "Expected >= 45 curated weight-control items, got {}",
        catalog.len()
    );
    let mut ids = HashSet::new();

    for food in &catalog {
        assert!(ids.insert(food.id), "Duplicate food id: {}", food.id);
        assert!(
            !food.where_to_buy_th.trim().is_empty(),
            "Missing where_to_buy_th on {}",
            food.id
        );
        assert!(
            food.sugar_g <= food.carbs_g + 0.01,
            "Sugar ({}) > Carbs ({}) on {}",
            food.sugar_g,
            food.carbs_g,
            food.id
        );
        let atwater = (food.protein_g * 4.0 + food.carbs_g * 4.0 + food.fat_g * 9.0).round() as i32;
        let diff = (food.calories - atwater).abs();
        assert!(
            diff <= 10,
            "Catalog item {} ({}) calories={} diverges from 4P+4C+9F={} (diff={})",
            food.id,
            food.name_th,
            food.calories,
            atwater,
            diff
        );

        // ทดสอบทุกตัวเลือกการปรับแต่ง (ทัพพี, ผัดน้ำ, ความหวาน, โปรตีนเสริม)
        for scoops in [0.5, 1.0, 2.0] {
            for cm in [CookingMod::WaterStirFryOrLessOil, CookingMod::Normal, CookingMod::ExtraCrispyOrCreamy] {
                for sw in [SweetnessLevel::Zero, SweetnessLevel::Quarter, SweetnessLevel::Normal100] {
                    for ad in [ProteinAddon::None, ProteinAddon::BoiledEgg, ProteinAddon::ExtraChickenBreast] {
                        let c = customize_thai_food(food, scoops, cm, ad, sw, 1.5);
                        assert!(c.sugar_g <= c.carbs_g + 0.1);
                        let calc = (c.protein_g * 4.0 + c.carbs_g * 4.0 + c.fat_g * 9.0).round() as i32;
                        assert!(
                            (c.calories - calc).abs() <= 6,
                            "Customized {} mismatch: cal={} vs 4P+4C+9F={}",
                            food.id,
                            c.calories,
                            calc
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn audit_reconciler_repairs_llm_hallucinated_calories_and_sugar() {
    let bad_ai_item = AnalyzedFoodItem {
        name: "ข้าวกะเพราไก่จำลอง".to_string(),
        portion_unit: "จาน".to_string(),
        portion_amount: 1.0,
        calories: 150, // ผิด! เพราะสารอาหารด้านล่างรวมได้ 4*30 + 4*45 + 9*12 = 120 + 180 + 108 = 408 kcal
        protein_g: 30.0,
        carbs_g: 45.0,
        fat_g: 12.0,
        sodium_mg: 800,
        sugar_g: 60.0, // ผิด! น้ำตาลเกินคาร์โบไฮเดรตรวม
    };

    let fixed = reconcile_food_item_macros(bad_ai_item);
    assert_eq!(fixed.calories, 408);
    assert_eq!(fixed.sugar_g, 45.0);
}
