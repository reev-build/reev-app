use reev_services::automation_schedule::*;
use reev_services::ServiceError;

const OFF: i64 = 2 * 3600; // Cairo-like fixed offset
fn t(y: i64, mo: i64, d: i64, h: i64, mi: i64, s: i64) -> i64 {
    // local wall clock -> ms with OFF
    let days = { let (yy, m) = if mo <= 2 { (y - 1, mo + 9) } else { (y, mo - 3) }; let era = yy.div_euclid(400); let yoe = yy - era * 400; let doy = (153 * m + 2) / 5 + d - 1; let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; era * 146_097 + doe - 719_468 };
    (days * 86_400 + h * 3600 + mi * 60 + s - OFF) * 1000
}

#[test]
fn cron_validation() {
    for ok in ["0 9 * * *", "*/5 * * * *", "30 18 * * 1,3,5", "0 9 * */2 1#1", "0 0 L * *", "0 9 * JAN MON-FRI"] { assert!(is_valid_cron_expr(ok), "{ok}"); }
    for bad in ["not a cron", "99 99 * * *", "", "* * * *", "*/0 * * * *", "0 9 32 * *"] { assert!(!is_valid_cron_expr(bad), "{bad}"); }
}

#[test]
fn cron_next_runs() {
    let from = t(2023, 11, 14, 20, 0, 0);
    assert_eq!(compute_next_run_at("0 9 * * *", from, OFF).unwrap(), Some(t(2023, 11, 15, 9, 0, 0)));
    assert_eq!(compute_next_run_at("0 9 * * *", t(2023, 11, 14, 8, 0, 0), OFF).unwrap(), Some(t(2023, 11, 14, 9, 0, 0)));
    assert_eq!(compute_next_run_at("* * * * *", t(2023, 11, 14, 8, 0, 30), OFF).unwrap(), Some(t(2023, 11, 14, 8, 1, 0)));
    // strictly after: exactly on a fire time moves to the next one
    assert_eq!(compute_next_run_at("*/15 * * * *", t(2023, 11, 14, 8, 15, 0), OFF).unwrap(), Some(t(2023, 11, 14, 8, 30, 0)));
    // 2023-11-14 is a Tuesday: Mon,Wed,Fri 18:30 -> Wed the 15th
    assert_eq!(compute_next_run_at("30 18 * * 1,3,5", from, OFF).unwrap(), Some(t(2023, 11, 15, 18, 30, 0)));
    // first Monday of the month (Dec 4 2023)
    assert_eq!(compute_next_run_at("0 9 * * 1#1", from, OFF).unwrap(), Some(t(2023, 12, 4, 9, 0, 0)));
    // last day of month, leap year Feb
    assert_eq!(compute_next_run_at("0 0 L * *", t(2024, 2, 1, 0, 0, 0), OFF).unwrap(), Some(t(2024, 2, 29, 0, 0, 0)));
    // Feb 29 only: next leap year
    assert_eq!(compute_next_run_at("0 0 29 2 *", t(2023, 3, 1, 0, 0, 0), OFF).unwrap(), Some(t(2024, 2, 29, 0, 0, 0)));
    // dom + dow both set: either matches (13th or any Friday)
    assert_eq!(compute_next_run_at("0 0 13 * 5", t(2023, 11, 14, 0, 0, 0), OFF).unwrap(), Some(t(2023, 11, 17, 0, 0, 0)));
    // offset matters: 09:00 UTC vs local
    assert_eq!(compute_next_run_at("0 9 * * *", 0, 0).unwrap(), Some(9 * 3600 * 1000));
}

#[test]
fn relative_delay_and_rule_math() {
    let from = t(2026, 7, 28, 14, 44, 28);
    let s = build_relative_delay_schedule(3, from, OFF);
    assert_eq!(s.cron_expr, "47 14 28 7 *");
    assert_eq!(s.rule.anchor_at, from);
    assert_eq!(compute_schedule_rule_next_run_at(&s.rule, from, OFF), Some(from + 3 * 60_000));
    // minute interval is anchored, not wall-clock aligned
    let r = ScheduleRule { unit: Unit::Minute, interval: 10, hour: 0, minute: 0, anchor_at: from, weekdays: None, month_days: None, months: None, monthly_mode: None };
    assert_eq!(compute_schedule_rule_next_run_at(&r, from + 25 * 60_000, OFF), Some(from + 30 * 60_000));
}

fn rule(unit: Unit, interval: i64, anchor: i64) -> ScheduleRule { ScheduleRule { unit, interval, hour: 9, minute: 30, anchor_at: anchor, weekdays: None, month_days: None, months: None, monthly_mode: None } }

#[test]
fn rule_units() {
    let anchor = t(2026, 7, 16, 8, 0, 0);
    let d = rule(Unit::Daily, 2, anchor);
    assert_eq!(compute_schedule_rule_next_run_at(&d, anchor, OFF), Some(t(2026, 7, 16, 9, 30, 0)));
    assert_eq!(compute_schedule_rule_next_run_at(&d, t(2026, 7, 16, 10, 0, 0), OFF), Some(t(2026, 7, 18, 9, 30, 0)));
    let h = ScheduleRule { minute: 15, ..rule(Unit::Hourly, 3, anchor) };
    assert_eq!(compute_schedule_rule_next_run_at(&h, anchor, OFF), Some(t(2026, 7, 16, 8, 15, 0)));
    // 2026-07-16 is Thursday; weekly Mon+Thu every week
    let w = ScheduleRule { weekdays: Some(vec![4, 1]), ..rule(Unit::Weekly, 1, anchor) };
    assert_eq!(compute_schedule_rule_next_run_at(&w, t(2026, 7, 16, 10, 0, 0), OFF), Some(t(2026, 7, 20, 9, 30, 0)));
    // monthly on the 31st skips short months
    let m = ScheduleRule { month_days: Some(vec![31]), monthly_mode: Some(MonthlyMode::Date), ..rule(Unit::Monthly, 1, t(2026, 8, 1, 0, 0, 0)) };
    assert_eq!(compute_schedule_rule_next_run_at(&m, t(2026, 8, 31, 12, 0, 0), OFF), Some(t(2026, 10, 31, 9, 30, 0)));
    // monthly weekday mode: first Monday of the month (Aug 3 2026)
    let mw = ScheduleRule { weekdays: Some(vec![1]), monthly_mode: Some(MonthlyMode::Weekday), ..rule(Unit::Monthly, 1, t(2026, 8, 1, 0, 0, 0)) };
    assert_eq!(compute_schedule_rule_next_run_at(&mw, t(2026, 8, 1, 0, 0, 0), OFF), Some(t(2026, 8, 3, 9, 30, 0)));
    // yearly Feb 29 only in leap years
    let y = ScheduleRule { months: Some(vec![2]), month_days: Some(vec![29]), ..rule(Unit::Yearly, 1, t(2026, 1, 1, 0, 0, 0)) };
    assert_eq!(compute_schedule_rule_next_run_at(&y, t(2026, 1, 1, 0, 0, 0), OFF), Some(t(2028, 2, 29, 9, 30, 0)));
}

#[test]
fn initial_run_one_shot_rules() {
    let from = t(2026, 7, 16, 17, 31, 30);
    assert_eq!(compute_initial_next_run_at("31 17 16 7 *", false, None, from, OFF).unwrap(), Some(from), "just missed: run now");
    let stale = |expr: &str, f: i64| match compute_initial_next_run_at(expr, false, None, f, OFF) { Err(ServiceError::Project(c)) => c == STALE_ONE_SHOT, _ => false };
    assert!(stale("34 14 28 7 *", t(2026, 7, 28, 14, 38, 53)));
    assert!(stale("34 14 28 7 *", t(2026, 7, 28, 14, 35, 0)));
    assert!(stale("31 17 16 7 *", t(2026, 7, 16, 17, 37, 0)));
    assert_eq!(compute_initial_next_run_at("31 17 16 7 *", true, None, from, OFF).unwrap(), Some(t(2027, 7, 16, 17, 31, 0)));
    assert_eq!(compute_initial_next_run_at("32 17 16 7 *", false, None, from, OFF).unwrap(), Some(t(2026, 7, 16, 17, 32, 0)));
    // older than the 30 min window keeps next-year semantics
    assert_eq!(compute_initial_next_run_at("31 17 16 7 *", false, None, t(2026, 7, 16, 19, 0, 0), OFF).unwrap(), Some(t(2027, 7, 16, 17, 31, 0)));
    assert!(is_one_shot(false, None) && is_one_shot(false, Some(1)) && !is_one_shot(false, Some(3)) && !is_one_shot(true, None));
}

#[test]
fn rule_validation_and_carrier() {
    let ok = rule(Unit::Daily, 1, 0);
    assert!(assert_valid_schedule_rule(&ok).is_ok());
    assert!(assert_valid_schedule_rule(&ScheduleRule { interval: 0, ..ok.clone() }).is_err());
    assert!(assert_valid_schedule_rule(&ScheduleRule { hour: 24, ..ok.clone() }).is_err());
    assert!(assert_valid_schedule_rule(&rule(Unit::Weekly, 1, 0)).is_err(), "weekly needs weekdays");
    assert!(assert_valid_schedule_rule(&ScheduleRule { interval: 1201, ..rule(Unit::Monthly, 1, 0) }).is_err());
    assert_eq!(schedule_rule_definition(&ScheduleRule { anchor_at: 1, ..ok.clone() }), schedule_rule_definition(&ScheduleRule { anchor_at: 2, ..ok.clone() }));

    let c = |f: &dyn Fn(&mut CarrierInput)| { let mut i = CarrierInput { interval_unit: Some(Unit::Hourly), interval: Some(50), ..Default::default() }; f(&mut i); assert_valid_interval_carrier(&i) };
    assert!(c(&|_| {}).is_ok());
    assert!(c(&|i| i.interval = None).is_err());
    assert!(c(&|i| i.interval = Some(201)).is_err());
    assert!(c(&|i| i.recurring = Some(false)).is_err());
    assert!(c(&|i| i.max_runs = Some(3)).is_err());
    assert!(c(&|i| i.has_schedule_rule = true).is_err());
    assert!(c(&|i| i.relative_delay_minutes = Some(5)).is_err());

    let anchor = t(2026, 7, 16, 8, 5, 0);
    let w = build_interval_schedule_rule(Unit::Weekly, 2, "30 18 * * 1,3", anchor, OFF);
    assert_eq!((w.hour, w.minute, w.weekdays.clone()), (18, 30, Some(vec![1, 3])));
    let mo = build_interval_schedule_rule(Unit::Monthly, 13, "* * * * *", anchor, OFF);
    assert_eq!((mo.month_days.clone(), mo.monthly_mode), (Some(vec![16]), Some(MonthlyMode::Date)));
    let mi = infer_minute_interval_rule("*/7 * * * *", anchor, OFF).unwrap();
    assert_eq!((mi.interval, mi.hour, mi.minute), (7, 8, 5));
    assert!(infer_minute_interval_rule("0 9 * * *", anchor, OFF).is_none() && infer_minute_interval_rule("*/0 * * * *", anchor, OFF).is_none());
}
