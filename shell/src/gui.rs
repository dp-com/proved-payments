//! The window. Not covered by proofs.
//!
//! Every number shown comes from the proved core, and every change goes
//! through `Store`, which lets the core compute it. There is no way to edit
//! stored data directly from the window.

use crate::core::{self, Date, DuePayment, Every};
use crate::import::{self, OldData};
use crate::store::{ActualPayment, Contract, Store, StoredDue};
use crate::text::{self, money};
use eframe::egui::{self, Align, Color32, Layout, RichText, Rounding, Vec2};
use egui_extras::{Column, TableBuilder};
use std::path::Path;

const ACCENT: Color32 = Color32::from_rgb(120, 160, 255);
const GOOD: Color32 = Color32::from_rgb(130, 220, 150);
const BAD: Color32 = Color32::from_rgb(255, 130, 120);
const MUTED: Color32 = Color32::from_rgb(150, 150, 160);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tab {
    Dashboard,
    Contracts,
    Dues,
    Payments,
    Forecast,
}

const TABS: [(Tab, &str); 5] = [
    (Tab::Dashboard, "Dashboard"),
    (Tab::Contracts, "Contracts"),
    (Tab::Dues, "Due payments"),
    (Tab::Payments, "Actual payments"),
    (Tab::Forecast, "Forecast"),
];

/// The fields for entering a due payment or an actual payment.
struct EntryForm {
    contract: Option<u64>,
    money_out: bool,
    amount: String,
    date: String,
    note: String,
}

impl EntryForm {
    fn new(today: i64) -> Self {
        EntryForm {
            contract: None,
            money_out: true,
            amount: String::new(),
            date: Date::from_day(today).to_string(),
            note: String::new(),
        }
    }

    /// Contract, signed amount in cents, and day number.
    fn read(&self) -> Result<(u64, i64, i64), String> {
        let contract = self.contract.ok_or("Choose a contract first.")?;
        let amount = self.amount.trim();
        if amount.starts_with(['-', '+']) {
            return Err("Enter the amount without a sign, and choose money in or money out.".into());
        }
        let cents = text::amount(amount)?;
        let day = text::day(self.date.trim())?;
        Ok((contract, if self.money_out { -cents } else { cents }, day))
    }
}

/// The unit of the interval of a repeated due payment.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Unit {
    Days,
    Weeks,
    Months,
    Years,
}

const UNITS: [(Unit, &str); 4] =
    [(Unit::Days, "days"), (Unit::Weeks, "weeks"), (Unit::Months, "months"), (Unit::Years, "years")];

/// The fields for repeating a due payment.
struct RepeatForm {
    on: bool,
    count: String,
    step: String,
    unit: Unit,
}

impl RepeatForm {
    fn new() -> Self {
        RepeatForm { on: false, count: "12".into(), step: "1".into(), unit: Unit::Months }
    }

    /// How many payments, and how far apart.
    fn read(&self) -> Result<(u64, Every), String> {
        let count: u64 = self
            .count
            .trim()
            .parse()
            .map_err(|_| "Enter how many payments as a whole number.".to_string())?;
        let step: u64 = self
            .step
            .trim()
            .parse()
            .map_err(|_| "Enter the interval as a whole number.".to_string())?;
        let every = match self.unit {
            Unit::Days => Every::Days(step),
            Unit::Weeks => Every::Weeks(step),
            Unit::Months => Every::Months(step),
            Unit::Years => Every::Years(step),
        };
        Ok((count, every))
    }
}

/// A database of the earlier app, read and waiting for the user to say which
/// contracts are money out.
struct ImportForm {
    file: String,
    old: OldData,
    /// One entry per contract of `old`: true for money out.
    money_out: Vec<bool>,
}

/// What a click in a table row or form asks for.
enum Click {
    Submit,
    Cancel,
    Edit(u64),
    AskDelete(u64),
    Delete(u64),
}

/// Something the user was asked to confirm deleting.
#[derive(Clone, Copy, PartialEq)]
enum Pending {
    Due(u64),
    Contract(u64),
    Payment(u64),
}

/// One line of the forecast table.
struct ForecastRow {
    day: i64,
    /// Change in the forecast on this day: the unpaid parts due on it.
    change: i64,
    forecast: i64,
}

pub struct App {
    store: Store,
    tab: Tab,
    today: i64,

    // What is stored, as last read.
    balance: i64,
    contracts: Vec<Contract>,
    dues: Vec<StoredDue>,
    payments: Vec<ActualPayment>,
    overdue: i64,
    forecast_rows: Vec<ForecastRow>,

    /// Result of the last action: whether it failed, and what to tell the user.
    message: Option<(bool, String)>,

    balance_text: String,
    contract_text: String,
    due_form: EntryForm,
    repeat: RepeatForm,
    pay_form: EntryForm,
    forecast_date: String,
    /// The due payment being edited in the form, if any.
    editing_due: Option<u64>,
    /// The actual payment being corrected in the form, if any.
    editing_payment: Option<u64>,
    /// The contract being renamed in the form, if any.
    renaming: Option<u64>,
    confirm: Option<Pending>,
    importing: Option<ImportForm>,

    #[cfg(debug_assertions)]
    frames: u32,
}

impl App {
    pub fn new(store: Store, today: i64) -> App {
        let mut app = App {
            store,
            tab: Tab::Dashboard,
            today,
            balance: 0,
            contracts: vec![],
            dues: vec![],
            payments: vec![],
            overdue: 0,
            forecast_rows: vec![],
            message: None,
            balance_text: String::new(),
            contract_text: String::new(),
            due_form: EntryForm::new(today),
            repeat: RepeatForm::new(),
            pay_form: EntryForm::new(today),
            forecast_date: Date::from_day(today).to_string(),
            editing_due: None,
            editing_payment: None,
            renaming: None,
            confirm: None,
            importing: None,
            #[cfg(debug_assertions)]
            frames: 0,
        };
        if let Err(e) = app.reload() {
            app.message = Some((true, e));
        }
        app
    }

    fn reload(&mut self) -> Result<(), String> {
        let e = |e: crate::store::Error| e.to_string();
        self.balance = self.store.balance().map_err(e)?;
        self.contracts = self.store.contracts().map_err(e)?;
        self.dues = self.store.stored_dues().map_err(e)?;
        self.payments = self.store.payments().map_err(e)?;

        let dues: Vec<DuePayment> = self.dues.iter().map(|s| s.due.clone()).collect();
        self.overdue = core::outstanding(&dues, self.today);

        // One line for today, then one for each later day on which something is due.
        let mut days: Vec<i64> =
            dues.iter().map(|p| p.due_day).filter(|d| *d > self.today).collect();
        days.dedup(); // stored_dues is ordered by due day
        self.forecast_rows.clear();
        let mut previous = self.balance;
        for day in std::iter::once(self.today).chain(days) {
            let forecast = core::forecast(self.balance, &dues, day);
            self.forecast_rows.push(ForecastRow { day, change: forecast - previous, forecast });
            previous = forecast;
        }
        Ok(())
    }

    /// Reports the outcome of an action and refreshes what is shown.
    fn finish(&mut self, outcome: Result<String, String>) {
        self.message = Some(match outcome.and_then(|ok| self.reload().map(|_| ok)) {
            Ok(text) => (false, text),
            Err(text) => (true, text),
        });
    }

    fn set_balance(&mut self) {
        let outcome = text::amount(self.balance_text.trim()).and_then(|cents| {
            self.store.set_balance(cents).map_err(|e| e.to_string())?;
            self.balance_text.clear();
            Ok(format!("Balance set to {}.", money(cents)))
        });
        self.finish(outcome);
    }

    /// Adds a contract, or renames the one being renamed.
    fn save_contract(&mut self) {
        let name = self.contract_text.trim().to_string();
        let outcome = if name.is_empty() {
            Err("Enter a description for the contract.".to_string())
        } else if let Some(id) = self.renaming {
            self.store.rename_contract(id, &name).map_err(|e| e.to_string()).map(|_| {
                self.contract_text.clear();
                self.renaming = None;
                format!("Contract {id} is now called {name}.")
            })
        } else {
            self.store.add_contract(&name).map_err(|e| e.to_string()).map(|id| {
                self.contract_text.clear();
                format!("Added contract {id}: {name}.")
            })
        };
        self.finish(outcome);
    }

    fn start_rename(&mut self, id: u64) {
        self.contract_text = self.contract_name(id);
        self.renaming = Some(id);
        self.confirm = None;
    }

    fn delete_contract(&mut self, id: u64) {
        self.confirm = None;
        if self.renaming == Some(id) {
            self.renaming = None;
            self.contract_text.clear();
        }
        let outcome = self
            .store
            .delete_contract(id)
            .map(|_| format!("Deleted contract {id}."))
            .map_err(|e| e.to_string());
        self.finish(outcome);
    }

    /// Puts a due payment into the form for editing.
    fn start_edit_due(&mut self, id: u64) {
        let Some(s) = self.dues.iter().find(|s| s.due.id == id) else { return };
        self.due_form = EntryForm {
            contract: Some(s.due.contract_id),
            money_out: s.due.amount <= 0,
            amount: money(s.due.amount).trim_start_matches('-').to_string(),
            date: Date::from_day(s.due.due_day).to_string(),
            note: s.description.clone(),
        };
        self.editing_due = Some(id);
        self.confirm = None;
    }

    fn cancel_edit_due(&mut self) {
        self.editing_due = None;
        self.due_form = EntryForm::new(self.today);
    }

    /// Adds a due payment, or saves the one being edited.
    fn save_due(&mut self) {
        match self.editing_due {
            None if self.repeat.on => self.add_recurring(),
            None => self.add_due(),
            Some(id) => {
                let outcome = self.due_form.read().and_then(|(_, cents, day)| {
                    let p = self
                        .store
                        .edit_due(id, cents, day, Some(self.due_form.note.trim()))
                        .map_err(|e| e.to_string())?;
                    Ok(format!("Changed due payment {}: {} on {}.", p.id, money(p.amount), Date::from_day(p.due_day)))
                });
                if outcome.is_ok() {
                    self.cancel_edit_due();
                }
                self.finish(outcome);
            }
        }
    }

    fn delete_due(&mut self, id: u64) {
        self.confirm = None;
        if self.editing_due == Some(id) {
            self.cancel_edit_due();
        }
        let outcome = self
            .store
            .delete_due(id)
            .map(|_| format!("Deleted due payment {id}."))
            .map_err(|e| e.to_string());
        self.finish(outcome);
    }

    fn add_due(&mut self) {
        let outcome = self.due_form.read().and_then(|(contract, cents, day)| {
            let p = self
                .store
                .add_due(contract, cents, day, self.due_form.note.trim())
                .map_err(|e| e.to_string())?;
            self.due_form.amount.clear();
            self.due_form.note.clear();
            Ok(format!("Added due payment {}: {} on {}.", p.id, money(p.amount), Date::from_day(p.due_day)))
        });
        self.finish(outcome);
    }

    fn add_recurring(&mut self) {
        let outcome = self.due_form.read().and_then(|(contract, cents, _)| {
            let start = text::date(self.due_form.date.trim())?;
            let (count, every) = self.repeat.read()?;
            let new = self
                .store
                .add_recurring(contract, cents, start, every, count, self.due_form.note.trim())
                .map_err(|e| e.to_string())?;
            self.due_form.amount.clear();
            self.due_form.note.clear();
            self.repeat.on = false;
            let (first, last) = (new[0].due_day, new[new.len() - 1].due_day);
            Ok(format!(
                "Added {} due payments of {}, from {} to {}.",
                new.len(),
                money(cents),
                Date::from_day(first),
                Date::from_day(last)
            ))
        });
        self.finish(outcome);
    }

    /// The dates the repeat fields would give, as text for the form.
    fn repeat_preview(&self) -> Option<String> {
        let start = text::date(self.due_form.date.trim()).ok()?;
        let (count, every) = self.repeat.read().ok()?;
        if count > crate::store::MAX_RECURRING {
            return None;
        }
        let new = core::add_recurring(&[], 0, 0, start, every, count)?;
        let day = |i: usize| Date::from_day(new[i].due_day).to_string();
        Some(match new.len() {
            1 => format!("One payment, on {}.", day(0)),
            2 => format!("On {} and {}.", day(0), day(1)),
            n => format!("On {}, {}, … the last on {}.", day(0), day(1), day(n - 1)),
        })
    }

    /// Puts an actual payment into the form for correcting.
    fn start_edit_payment(&mut self, id: u64) {
        let Some(p) = self.payments.iter().find(|p| p.id == id) else { return };
        self.pay_form = EntryForm {
            contract: Some(p.contract_id),
            money_out: p.amount <= 0,
            amount: money(p.amount).trim_start_matches('-').to_string(),
            date: Date::from_day(p.day).to_string(),
            note: p.description.clone(),
        };
        self.editing_payment = Some(id);
        self.confirm = None;
    }

    fn cancel_edit_payment(&mut self) {
        self.editing_payment = None;
        self.pay_form = EntryForm::new(self.today);
    }

    fn undo_payment(&mut self, id: u64) {
        self.confirm = None;
        if self.editing_payment == Some(id) {
            self.cancel_edit_payment();
        }
        let outcome = self
            .store
            .undo_payment(id)
            .map(|_| format!("Undid payment {id}. The balance and the due payments are as before it."))
            .map_err(|e| e.to_string());
        self.finish(outcome);
    }

    /// Records a payment, or corrects the one being edited.
    fn record_payment(&mut self) {
        let editing = self.editing_payment;
        let outcome = self.pay_form.read().and_then(|(contract, cents, day)| {
            let note = self.pay_form.note.trim();
            let credit = match editing {
                Some(id) => self.store.replace_payment(id, contract, cents, day, note),
                None => self.store.pay(contract, cents, day, note),
            }
            .map_err(|e| e.to_string())?;
            self.pay_form.amount.clear();
            self.pay_form.note.clear();
            let verb = if editing.is_some() { "Corrected payment to" } else { "Recorded payment of" };
            Ok(if credit == 0 {
                format!("{verb} {}.", money(cents))
            } else {
                format!(
                    "{verb} {}. {} could not be applied to any due payment (unallocated credit).",
                    money(cents),
                    money(credit)
                )
            })
        });
        if outcome.is_ok() && editing.is_some() {
            self.cancel_edit_payment();
        }
        self.finish(outcome);
    }

    fn backup(&mut self) {
        let Some(path) = rfd::FileDialog::new().set_file_name("proved_payments_backup.db").save_file()
        else {
            return;
        };
        let outcome = self
            .store
            .backup(&path)
            .map(|_| format!("Backup written to {}.", path.display()))
            .map_err(|e| e.to_string());
        self.finish(outcome);
    }

    fn choose_import(&mut self) {
        if let Some(path) = rfd::FileDialog::new().add_filter("Database", &["db"]).pick_file() {
            self.start_import(&path);
        }
    }

    /// Reads a database of the earlier app and shows what it holds.
    fn start_import(&mut self, path: &Path) {
        let empty = self.store.is_empty().map_err(|e| e.to_string());
        let outcome = empty.and_then(|empty| {
            if !empty {
                return Err("Data can only be imported into an empty database: one with no contracts, \
                            due payments or actual payments yet."
                    .to_string());
            }
            let old = import::read(path)?;
            let money_out = vec![false; old.contracts.len()];
            self.importing = Some(ImportForm { file: path.display().to_string(), old, money_out });
            Ok("Choose the direction of each contract, then import.".to_string())
        });
        self.finish(outcome);
    }

    fn confirm_import(&mut self) {
        let Some(form) = self.importing.take() else { return };
        let money_out: Vec<u64> =
            form.old.contracts.iter().zip(&form.money_out).filter(|(_, out)| **out).map(|(c, _)| c.id).collect();
        let outcome = self
            .store
            .import(&form.old, &money_out)
            .map(|_| {
                format!(
                    "Imported {} contracts, {} due payments and {} actual payments. Now set today's real balance.",
                    form.old.contracts.len(),
                    form.old.dues.len(),
                    form.old.payments.len()
                )
            })
            .map_err(|e| e.to_string());
        self.tab = Tab::Dashboard;
        self.finish(outcome);
    }

    fn draw_import(&mut self, ui: &mut egui::Ui) {
        title(ui, "Import from the earlier app");
        let Some(form) = self.importing.as_mut() else { return };
        ui.label(RichText::new(&form.file).color(MUTED));
        ui.add_space(8.0);
        ui.label(
            "The earlier app did not record whether a payment was money in or money out. \
             Choose it for each contract; it applies to all its due payments and actual payments.",
        );
        ui.add_space(12.0);
        egui::Grid::new("import").num_columns(5).spacing([24.0, 8.0]).striped(true).show(ui, |ui| {
            ui.strong("No.");
            ui.strong("Contract");
            ui.strong("Due payments");
            ui.strong("Actual payments");
            ui.strong("Direction");
            ui.end_row();
            for (c, out) in form.old.contracts.iter().zip(form.money_out.iter_mut()) {
                ui.label(c.id.to_string());
                ui.label(&c.description);
                ui.label(form.old.dues.iter().filter(|d| d.contract_id == c.id).count().to_string());
                ui.label(form.old.payments.iter().filter(|p| p.contract_id == c.id).count().to_string());
                ui.horizontal(|ui| {
                    ui.radio_value(out, false, "Money in");
                    ui.radio_value(out, true, "Money out");
                });
                ui.end_row();
            }
        });
        ui.add_space(12.0);
        for (table, rows) in &form.old.ignored {
            ui.label(RichText::new(format!("Not imported: table `{table}` ({rows} rows), which this program has no use for.")).color(MUTED));
        }
        ui.label(RichText::new(
            "Imported actual payments are kept as history: they do not change the balance or the due payments, \
             and cannot be undone or corrected afterwards. The file itself is not changed.",
        ).color(MUTED));
        ui.add_space(12.0);
        let mut go = None;
        ui.horizontal(|ui| {
            if ui.button("Import").clicked() {
                go = Some(true);
            }
            if ui.button("Cancel").clicked() {
                go = Some(false);
            }
        });
        match go {
            Some(true) => self.confirm_import(),
            Some(false) => {
                self.importing = None;
                self.message = Some((false, "Nothing was imported.".into()));
            }
            None => {}
        }
    }

    fn contract_name(&self, id: u64) -> String {
        self.contracts
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.description.clone())
            .unwrap_or_else(|| format!("contract {id}"))
    }

    /// Draws the whole window.
    fn ui(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("nav")
            .exact_width(190.0)
            .frame(egui::Frame::none().fill(Color32::from_rgb(20, 20, 25)).inner_margin(16.0))
            .show(ctx, |ui| {
                ui.heading(RichText::new("Proved Payments").size(20.0).color(ACCENT));
                ui.label(RichText::new("Calculations proved in Lean").color(MUTED).small());
                ui.add_space(24.0);
                for (tab, label) in TABS {
                    ui.selectable_value(&mut self.tab, tab, label);
                    ui.add_space(4.0);
                }
                ui.add_space(20.0);
                ui.separator();
                ui.add_space(8.0);
                if ui.button("Back up database…").clicked() {
                    self.backup();
                }
                ui.add_space(4.0);
                if ui.button("Import from earlier app…").clicked() {
                    self.choose_import();
                }
            });

        egui::TopBottomPanel::bottom("status")
            .frame(egui::Frame::none().fill(Color32::from_rgb(12, 12, 15)).inner_margin(10.0))
            .show(ctx, |ui| match &self.message {
                Some((failed, text)) => {
                    ui.label(RichText::new(text).color(if *failed { BAD } else { GOOD }));
                }
                None => {
                    ui.label(RichText::new("Ready.").color(MUTED));
                }
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(Color32::from_rgb(28, 28, 30)).inner_margin(24.0))
            .show(ctx, |ui| match self.tab {
                _ if self.importing.is_some() => self.draw_import(ui),
                Tab::Dashboard => self.draw_dashboard(ui),
                Tab::Contracts => self.draw_contracts(ui),
                Tab::Dues => self.draw_dues(ui),
                Tab::Payments => self.draw_payments(ui),
                Tab::Forecast => self.draw_forecast(ui),
            });
    }

    fn draw_dashboard(&mut self, ui: &mut egui::Ui) {
        title(ui, "Dashboard");
        let last = self.forecast_rows.last().map(|r| r.forecast).unwrap_or(self.balance);
        ui.horizontal_wrapped(|ui| {
            stat_card(ui, "Balance today", &money(self.balance), ACCENT);
            stat_card(ui, "Unpaid, due by today", &money(self.overdue), Color32::from_rgb(255, 200, 150));
            stat_card(ui, "After everything due", &money(last), GOOD);
        });
        ui.add_space(8.0);
        ui.label(
            RichText::new(format!("Today is {}.", Date::from_day(self.today))).color(MUTED),
        );

        ui.add_space(24.0);
        ui.strong("Set today's real balance");
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.balance_text)
                    .desired_width(120.0)
                    .hint_text("1000.00"),
            );
            if ui.button("Set balance").clicked() {
                self.set_balance();
            }
        });
        ui.label(
            RichText::new("Recording an actual payment moves the balance by itself.").color(MUTED).small(),
        );

        ui.add_space(24.0);
        ui.strong("Forecast for a date");
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.forecast_date)
                    .desired_width(120.0)
                    .hint_text("YYYY-MM-DD"),
            );
            match text::day(self.forecast_date.trim()) {
                Ok(day) => {
                    let dues: Vec<DuePayment> = self.dues.iter().map(|s| s.due.clone()).collect();
                    let value = core::forecast(self.balance, &dues, day);
                    ui.label(RichText::new(money(value)).size(18.0).strong());
                    ui.label(RichText::new("expected at the end of that day").color(MUTED));
                }
                Err(_) => {
                    ui.label(RichText::new("Enter a date as YYYY-MM-DD.").color(MUTED));
                }
            }
        });
    }

    fn draw_contracts(&mut self, ui: &mut egui::Ui) {
        title(ui, "Contracts");
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.contract_text)
                    .desired_width(260.0)
                    .hint_text("Description, e.g. Rent"),
            );
            if self.renaming.is_some() {
                if ui.button("Save name").clicked() {
                    self.save_contract();
                }
                if ui.button("Cancel").clicked() {
                    self.renaming = None;
                    self.contract_text.clear();
                }
            } else if ui.button("Add contract").clicked() {
                self.save_contract();
            }
        });
        ui.add_space(12.0);
        let mut click = None;
        TableBuilder::new(ui)
            .striped(true)
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::initial(50.0))
            .column(Column::initial(300.0).clip(true))
            .column(Column::remainder())
            .header(22.0, |mut header| {
                header.col(|ui| { ui.strong("No."); });
                header.col(|ui| { ui.strong("Description"); });
                header.col(|_| {});
            })
            .body(|mut body| {
                for c in &self.contracts {
                    body.row(26.0, |mut row| {
                        row.col(|ui| { ui.label(c.id.to_string()); });
                        row.col(|ui| { ui.label(&c.description); });
                        row.col(|ui| {
                            row_buttons(ui, c.id, "Rename", "Delete", self.confirm == Some(Pending::Contract(c.id)), &mut click);
                        });
                    });
                }
            });
        match click {
            Some(Click::Edit(id)) => self.start_rename(id),
            Some(Click::AskDelete(id)) => self.confirm = Some(Pending::Contract(id)),
            Some(Click::Delete(id)) => self.delete_contract(id),
            Some(Click::Cancel) => self.confirm = None,
            _ => {}
        }
    }

    fn draw_dues(&mut self, ui: &mut egui::Ui) {
        title(ui, "Due payments");
        let mut click = None;
        let editing = self.editing_due.is_some();
        let button = if editing {
            "Save changes"
        } else if self.repeat.on {
            "Add due payments"
        } else {
            "Add due payment"
        };
        if let Some(id) = self.editing_due {
            ui.label(RichText::new(format!("Changing due payment {id}. Its contract stays the same.")).color(ACCENT));
            ui.add_space(4.0);
        }
        match entry_form(ui, "due", &mut self.due_form, &self.contracts, "Due date", button, editing, editing) {
            Some(Click::Submit) => self.save_due(),
            Some(Click::Cancel) => self.cancel_edit_due(),
            _ => {}
        }
        if !editing && !self.contracts.is_empty() {
            let preview = if self.repeat.on { self.repeat_preview() } else { None };
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                ui.checkbox(&mut self.repeat.on, "Repeat");
                if self.repeat.on {
                    ui.add(egui::TextEdit::singleline(&mut self.repeat.count).desired_width(36.0));
                    ui.label("payments, one every");
                    ui.add(egui::TextEdit::singleline(&mut self.repeat.step).desired_width(28.0));
                    let chosen = UNITS.iter().find(|(u, _)| *u == self.repeat.unit).map_or("", |(_, n)| *n);
                    egui::ComboBox::from_id_source("repeat_unit").selected_text(chosen).width(80.0).show_ui(ui, |ui| {
                        for (unit, name) in UNITS {
                            ui.selectable_value(&mut self.repeat.unit, unit, name);
                        }
                    });
                    ui.label(RichText::new(preview.unwrap_or_default()).color(MUTED));
                }
            });
        }
        ui.add_space(12.0);
        TableBuilder::new(ui)
            .striped(true)
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::exact(32.0))
            .column(Column::initial(110.0).clip(true))
            .column(Column::exact(82.0))
            .columns(Column::exact(84.0), 3)
            .column(Column::remainder().clip(true))
            .column(Column::exact(130.0))
            .header(22.0, |mut header| {
                header.col(|ui| { ui.strong("No."); });
                header.col(|ui| { ui.strong("Contract"); });
                header.col(|ui| { ui.strong("Due date"); });
                header.col(|ui| { right(ui, |ui| { ui.strong("Amount"); }); });
                header.col(|ui| { right(ui, |ui| { ui.strong("Paid"); }); });
                header.col(|ui| { right(ui, |ui| { ui.strong("Unpaid"); }); });
                header.col(|ui| { ui.strong("Note"); });
                header.col(|_| {});
            })
            .body(|mut body| {
                for s in &self.dues {
                    let p = &s.due;
                    let unpaid = p.amount - p.paid;
                    let late = unpaid != 0 && p.due_day < self.today;
                    body.row(26.0, |mut row| {
                        row.col(|ui| { ui.label(p.id.to_string()); });
                        row.col(|ui| { ui.label(self.contract_name(p.contract_id)); });
                        row.col(|ui| {
                            let date = RichText::new(Date::from_day(p.due_day).to_string());
                            ui.label(if late { date.color(BAD) } else { date });
                        });
                        row.col(|ui| { amount_cell(ui, p.amount); });
                        row.col(|ui| { amount_cell(ui, p.paid); });
                        row.col(|ui| {
                            if unpaid == 0 {
                                right(ui, |ui| { ui.label(RichText::new("paid").color(GOOD)); });
                            } else {
                                amount_cell(ui, unpaid);
                            }
                        });
                        row.col(|ui| { ui.label(&s.description); });
                        row.col(|ui| {
                            row_buttons(ui, p.id, "Edit", "Delete", self.confirm == Some(Pending::Due(p.id)), &mut click);
                        });
                    });
                }
            });
        match click {
            Some(Click::Edit(id)) => self.start_edit_due(id),
            Some(Click::AskDelete(id)) => self.confirm = Some(Pending::Due(id)),
            Some(Click::Delete(id)) => self.delete_due(id),
            Some(Click::Cancel) => self.confirm = None,
            _ => {}
        }
    }

    fn draw_payments(&mut self, ui: &mut egui::Ui) {
        title(ui, "Actual payments");
        let mut click = None;
        let editing = self.editing_payment.is_some();
        let button = if editing { "Save correction" } else { "Record payment" };
        if let Some(id) = self.editing_payment {
            ui.label(
                RichText::new(format!(
                    "Correcting payment {id}: it is undone and recorded again with these details."
                ))
                .color(ACCENT),
            );
            ui.add_space(4.0);
        }
        match entry_form(ui, "pay", &mut self.pay_form, &self.contracts, "Date paid", button, editing, false) {
            Some(Click::Submit) => self.record_payment(),
            Some(Click::Cancel) => self.cancel_edit_payment(),
            _ => {}
        }
        ui.label(
            RichText::new(
                "A payment is applied to the contract's due payments, earliest first. \
                 What exceeds one carries over to the next.",
            )
            .color(MUTED)
            .small(),
        );
        ui.add_space(12.0);
        TableBuilder::new(ui)
            .striped(true)
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::initial(40.0))
            .column(Column::initial(130.0).clip(true))
            .column(Column::initial(90.0))
            .columns(Column::initial(90.0), 2)
            .column(Column::remainder().clip(true))
            .column(Column::exact(130.0))
            .header(22.0, |mut header| {
                header.col(|ui| { ui.strong("No."); });
                header.col(|ui| { ui.strong("Contract"); });
                header.col(|ui| { ui.strong("Date"); });
                header.col(|ui| { right(ui, |ui| { ui.strong("Amount"); }); });
                header.col(|ui| { right(ui, |ui| { ui.strong("Not applied"); }); });
                header.col(|ui| { ui.strong("Note"); });
                header.col(|_| {});
            })
            .body(|mut body| {
                for p in self.payments.iter().rev() {
                    body.row(26.0, |mut row| {
                        row.col(|ui| { ui.label(p.id.to_string()); });
                        row.col(|ui| { ui.label(self.contract_name(p.contract_id)); });
                        row.col(|ui| { ui.label(Date::from_day(p.day).to_string()); });
                        row.col(|ui| { amount_cell(ui, p.amount); });
                        row.col(|ui| {
                            if p.credit != 0 {
                                amount_cell(ui, p.credit);
                            }
                        });
                        row.col(|ui| { ui.label(&p.description); });
                        row.col(|ui| {
                            if p.can_undo {
                                row_buttons(ui, p.id, "Edit", "Undo", self.confirm == Some(Pending::Payment(p.id)), &mut click);
                            }
                        });
                    });
                }
            });
        match click {
            Some(Click::Edit(id)) => self.start_edit_payment(id),
            Some(Click::AskDelete(id)) => self.confirm = Some(Pending::Payment(id)),
            Some(Click::Delete(id)) => self.undo_payment(id),
            Some(Click::Cancel) => self.confirm = None,
            _ => {}
        }
    }

    fn draw_forecast(&mut self, ui: &mut egui::Ui) {
        title(ui, "Forecast");
        ui.label(
            RichText::new(
                "Expected balance at the end of each day on which something is due, if every \
                 unpaid part is paid on its due day. The first line includes everything already overdue.",
            )
            .color(MUTED),
        );
        ui.add_space(12.0);
        TableBuilder::new(ui)
            .striped(true)
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::initial(110.0))
            .columns(Column::initial(120.0), 2)
            .column(Column::remainder())
            .header(22.0, |mut header| {
                header.col(|ui| { ui.strong("Date"); });
                header.col(|ui| { right(ui, |ui| { ui.strong("Change"); }); });
                header.col(|ui| { right(ui, |ui| { ui.strong("Expected balance"); }); });
                header.col(|_| {});
            })
            .body(|mut body| {
                for (i, r) in self.forecast_rows.iter().enumerate() {
                    body.row(26.0, |mut row| {
                        row.col(|ui| {
                            let date = Date::from_day(r.day).to_string();
                            ui.label(if i == 0 { format!("{date} (today)") } else { date });
                        });
                        row.col(|ui| { amount_cell(ui, r.change); });
                        row.col(|ui| {
                            right(ui, |ui| {
                                let text = RichText::new(money(r.forecast)).strong();
                                ui.label(if r.forecast < 0 { text.color(BAD) } else { text });
                            });
                        });
                        row.col(|_| {});
                    });
                }
            });
    }
}

fn title(ui: &mut egui::Ui, text: &str) {
    ui.heading(RichText::new(text).size(24.0).color(Color32::WHITE));
    ui.add_space(14.0);
}

fn right(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui)) {
    ui.with_layout(Layout::right_to_left(Align::Center), content);
}

fn amount_cell(ui: &mut egui::Ui, cents: i64) {
    right(ui, |ui| {
        ui.label(RichText::new(money(cents)).monospace());
    });
}

fn stat_card(ui: &mut egui::Ui, title: &str, value: &str, color: Color32) {
    egui::Frame::none()
        .fill(Color32::from_rgb(38, 38, 42))
        .rounding(Rounding::same(8.0))
        .inner_margin(Vec2::new(18.0, 14.0))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_min_width(140.0);
                ui.label(RichText::new(title).size(13.0).color(MUTED));
                ui.label(RichText::new(value).size(24.0).color(color).strong());
            });
        });
}

/// The buttons at the end of a table row: edit and delete, or the question
/// that follows a click on delete.
fn row_buttons(
    ui: &mut egui::Ui,
    id: u64,
    edit: &str,
    delete: &str,
    asking: bool,
    click: &mut Option<Click>,
) {
    if asking {
        ui.label(RichText::new(format!("{delete}?")).color(BAD));
        if ui.small_button("Yes").clicked() {
            *click = Some(Click::Delete(id));
        }
        if ui.small_button("No").clicked() {
            *click = Some(Click::Cancel);
        }
    } else {
        if ui.small_button(edit).clicked() {
            *click = Some(Click::Edit(id));
        }
        if ui.small_button(delete).clicked() {
            *click = Some(Click::AskDelete(id));
        }
    }
}

/// Draws the fields of an entry form and reports a click on its buttons.
/// While `editing`, a cancel button shows. `lock_contract` greys out the contract.
fn entry_form(
    ui: &mut egui::Ui,
    id: &str,
    form: &mut EntryForm,
    contracts: &[Contract],
    date_label: &str,
    button: &str,
    editing: bool,
    lock_contract: bool,
) -> Option<Click> {
    let mut clicked = None;
    egui::Frame::none()
        .fill(Color32::from_rgb(34, 34, 38))
        .rounding(Rounding::same(8.0))
        .inner_margin(12.0)
        .show(ui, |ui| {
            if contracts.is_empty() {
                ui.label(RichText::new("Add a contract first, on the Contracts page.").color(MUTED));
                return;
            }
            ui.horizontal_wrapped(|ui| {
                let chosen = form
                    .contract
                    .and_then(|id| contracts.iter().find(|c| c.id == id))
                    .map(|c| c.description.as_str())
                    .unwrap_or("Choose contract");
                ui.add_enabled_ui(!lock_contract, |ui| {
                    egui::ComboBox::from_id_source(id).selected_text(chosen).show_ui(ui, |ui| {
                        for c in contracts {
                            ui.selectable_value(&mut form.contract, Some(c.id), &c.description);
                        }
                    });
                });
                ui.radio_value(&mut form.money_out, true, "Money out");
                ui.radio_value(&mut form.money_out, false, "Money in");
                ui.add(egui::TextEdit::singleline(&mut form.amount).desired_width(90.0).hint_text("500.00"));
                ui.label(date_label);
                ui.add(egui::TextEdit::singleline(&mut form.date).desired_width(90.0).hint_text("YYYY-MM-DD"));
                ui.add(egui::TextEdit::singleline(&mut form.note).desired_width(140.0).hint_text("Note (optional)"));
                if ui.button(button).clicked() {
                    clicked = Some(Click::Submit);
                }
                if editing && ui.button("Cancel").clicked() {
                    clicked = Some(Click::Cancel);
                }
            });
        });
    clicked
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.ui(ctx);
        #[cfg(debug_assertions)]
        self.development_screenshot(ctx);
    }
}

#[cfg(debug_assertions)]
impl App {
    /// Development aid, absent from release builds: with `PP_SCREENSHOT=file.ppm`
    /// set, saves a picture of the window and exits. `PP_TAB=2` picks the page.
    fn development_screenshot(&mut self, ctx: &egui::Context) {
        let Ok(path) = std::env::var("PP_SCREENSHOT") else { return };
        self.frames += 1;
        if self.frames == 1 {
            self.repeat.on = std::env::var("PP_REPEAT").is_ok();
            if let Ok(file) = std::env::var("PP_IMPORT") {
                self.start_import(Path::new(&file));
            }
            if let Some(n) = std::env::var("PP_TAB").ok().and_then(|t| t.parse::<usize>().ok()) {
                self.tab = TABS[n % TABS.len()].0;
            }
        }
        if self.frames == 5 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
        }
        let image = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(image) = image {
            let mut bytes = format!("P6\n{} {}\n255\n", image.size[0], image.size[1]).into_bytes();
            for p in &image.pixels {
                bytes.extend_from_slice(&[p.r(), p.g(), p.b()]);
            }
            std::fs::write(&path, bytes).expect("write screenshot");
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint();
    }
}

/// Shown instead of the app when the database cannot be used.
struct Refused(String);

impl eframe::App for Refused {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(20.0);
            ui.heading("The database cannot be opened");
            ui.add_space(10.0);
            ui.label(RichText::new(&self.0).color(BAD));
            ui.add_space(10.0);
            ui.label("Nothing was changed. Restore a backup, or open another file with --db FILE.");
        });
    }
}

/// Opens the window on the database at `db`.
pub fn run(db: &Path) -> Result<(), String> {
    let opened = Store::open(db).map_err(|e| format!("{}: {e}", db.display()));
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1080.0, 660.0])
            .with_min_inner_size([640.0, 420.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Proved Payments",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            match opened {
                Ok(store) => Box::new(App::new(store, text::today())),
                Err(why) => Box::new(Refused(why)),
            }
        }),
    )
    .map_err(|e| format!("the window could not be opened: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TODAY: i64 = 20; // rent of day 10 is overdue

    fn app() -> App {
        let mut s = Store::in_memory();
        s.set_balance(100_000).unwrap();
        let rent = s.add_contract("Rent").unwrap();
        let salary = s.add_contract("Salary").unwrap();
        s.add_due(rent, -50_000, 10, "January").unwrap();
        s.add_due(salary, 250_000, 27, "").unwrap();
        s.add_due(rent, -50_000, 40, "February").unwrap();
        s.add_due(rent, -50_000, 40, "Service charge").unwrap();
        App::new(s, TODAY)
    }

    fn failed(app: &App) -> bool {
        app.message.as_ref().map(|m| m.0).unwrap_or(false)
    }

    #[test]
    fn every_page_draws() {
        let mut app = app();
        app.pay_form = EntryForm { contract: Some(1), amount: "700".into(), ..EntryForm::new(TODAY) };
        app.record_payment();
        app.confirm = Some(Pending::Due(2));
        for (tab, _) in TABS {
            app.tab = tab;
            if tab == Tab::Contracts {
                app.confirm = Some(Pending::Contract(1));
                app.start_rename(2);
            }
            if tab == Tab::Forecast {
                app.confirm = Some(Pending::Payment(1));
                app.start_edit_payment(1);
                app.tab = Tab::Payments;
                let ctx = egui::Context::default();
                let _ = ctx.run(egui::RawInput::default(), |ctx| app.ui(ctx));
                app.tab = tab;
            }
            if tab == Tab::Payments {
                app.start_edit_due(2);
                app.tab = Tab::Dues;
                let ctx = egui::Context::default();
                let _ = ctx.run(egui::RawInput::default(), |ctx| app.ui(ctx));
                app.tab = tab;
            }
            let ctx = egui::Context::default();
            for _ in 0..2 {
                let _ = ctx.run(egui::RawInput::default(), |ctx| app.ui(ctx));
            }
        }
        let mut refused = Refused("broken".into());
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| ui.label(&refused.0));
        });
        refused.0.clear();
    }

    #[test]
    fn forecast_lines_start_today_and_follow_due_days() {
        let app = app();
        assert_eq!(app.overdue, -50_000);
        let rows: Vec<(i64, i64, i64)> =
            app.forecast_rows.iter().map(|r| (r.day, r.change, r.forecast)).collect();
        assert_eq!(rows, vec![(20, -50_000, 50_000), (27, 250_000, 300_000), (40, -100_000, 200_000)]);
    }

    #[test]
    fn forms_go_through_the_store() {
        let mut app = app();
        app.balance_text = "2000".into();
        app.set_balance();
        assert_eq!(app.balance, 200_000);

        app.contract_text = " Insurance ".into();
        app.save_contract();
        assert_eq!(app.contracts.last().unwrap().description, "Insurance");

        app.due_form = EntryForm {
            contract: Some(3),
            amount: "120.50".into(),
            date: "1970-03-01".into(),
            ..EntryForm::new(TODAY)
        };
        app.add_due();
        assert!(!failed(&app));
        let added = &app.dues.last().unwrap().due;
        assert_eq!((added.contract_id, added.amount, added.due_day, added.paid), (3, -12_050, 59, 0));

        app.pay_form = EntryForm { contract: Some(1), amount: "700".into(), ..EntryForm::new(TODAY) };
        app.record_payment();
        assert!(!failed(&app));
        assert_eq!(app.balance, 130_000);
        assert_eq!(app.payments.len(), 1);
        assert_eq!(app.overdue, 0);
        assert!(app.pay_form.amount.is_empty());
    }

    #[test]
    fn repeated_due_payments_can_be_added_from_the_window() {
        let mut app = app();
        let before = app.dues.len();
        app.due_form = EntryForm {
            contract: Some(1),
            amount: "500".into(),
            date: "2027-01-31".into(),
            note: "Rent 2027".into(),
            ..EntryForm::new(TODAY)
        };
        app.repeat = RepeatForm { on: true, count: "3".into(), step: "1".into(), unit: Unit::Months };
        assert_eq!(app.repeat_preview().unwrap(), "On 2027-01-31, 2027-02-28, … the last on 2027-03-31.");
        app.save_due();
        assert!(!failed(&app));
        assert_eq!(app.message.as_ref().unwrap().1, "Added 3 due payments of -500.00, from 2027-01-31 to 2027-03-31.");
        assert_eq!(app.dues.len(), before + 3);
        assert!(!app.repeat.on);

        // A bad count or a date that does not exist stores nothing.
        app.due_form.amount = "500".into();
        app.repeat = RepeatForm { on: true, count: "many".into(), ..RepeatForm::new() };
        app.save_due();
        assert!(failed(&app));
        app.repeat = RepeatForm { on: true, count: "0".into(), ..RepeatForm::new() };
        app.save_due();
        assert!(failed(&app));
        app.due_form.date = "2027-02-30".into();
        app.repeat = RepeatForm { on: true, ..RepeatForm::new() };
        app.save_due();
        assert!(failed(&app));
        assert_eq!(app.dues.len(), before + 3);
    }

    #[test]
    fn the_earlier_apps_data_can_be_imported_from_the_window() {
        let path = crate::import::tests::old_file("gui", "");

        // Not into a database that already holds data.
        let mut used = app();
        used.start_import(&path);
        assert!(failed(&used));
        assert!(used.importing.is_none());

        let mut app = App::new(Store::in_memory(), TODAY);
        app.start_import(&path);
        assert!(!failed(&app));
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| app.ui(ctx));
        assert!(app.dues.is_empty());
        app.importing.as_mut().unwrap().money_out[1] = true;
        app.confirm_import();
        assert!(!failed(&app));
        assert!(app.importing.is_none());
        assert_eq!(app.contracts.len(), 2);
        let amounts: Vec<i64> = app.dues.iter().map(|d| d.due.amount).collect();
        assert_eq!(amounts, vec![50_000, -8_010]);
        assert_eq!(app.payments.len(), 2);
        assert_eq!(app.balance, 0);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn due_payments_can_be_edited_and_deleted_from_the_window() {
        let mut app = app();
        app.pay_form = EntryForm { contract: Some(1), amount: "200".into(), ..EntryForm::new(TODAY) };
        app.record_payment(); // -200.00 on due payment 1

        // Editing fills the form with what is stored.
        app.start_edit_due(1);
        assert_eq!(app.due_form.amount, "500.00");
        assert!(app.due_form.money_out);
        assert_eq!((app.due_form.date.as_str(), app.due_form.note.as_str()), ("1970-01-11", "January"));

        // Less than what was paid is refused and the form stays open.
        app.due_form.amount = "150".into();
        app.save_due();
        assert!(failed(&app));
        assert_eq!(app.editing_due, Some(1));
        assert_eq!(app.dues[0].due.amount, -50_000);

        app.due_form.amount = "450".into();
        app.due_form.date = "1970-01-13".into();
        app.due_form.note = "Jan".into();
        app.save_due();
        assert!(!failed(&app));
        assert_eq!(app.editing_due, None);
        let d = &app.dues[0];
        assert_eq!((d.due.id, d.due.amount, d.due.due_day, d.due.paid), (1, -45_000, 12, -20_000));
        assert_eq!(d.description, "Jan");
        assert!(app.due_form.amount.is_empty());

        // A partly paid due payment cannot be deleted; an unpaid one can.
        app.delete_due(1);
        assert!(failed(&app));
        assert_eq!(app.dues.len(), 4);
        app.delete_due(4);
        assert!(!failed(&app));
        assert_eq!(app.dues.len(), 3);
    }

    #[test]
    fn payments_can_be_corrected_and_undone_from_the_window() {
        let mut app = app();
        app.pay_form = EntryForm { contract: Some(1), amount: "700".into(), note: "typo".into(), ..EntryForm::new(TODAY) };
        app.record_payment();
        assert_eq!(app.balance, 30_000);

        app.start_edit_payment(1);
        assert_eq!((app.pay_form.amount.as_str(), app.pay_form.note.as_str()), ("700.00", "typo"));
        app.pay_form.amount = "70".into();
        app.pay_form.note = "fixed".into();
        app.record_payment();
        assert!(!failed(&app));
        assert_eq!(app.editing_payment, None);
        assert_eq!(app.balance, 93_000);
        assert_eq!((app.payments.len(), app.payments[0].id, app.payments[0].amount), (1, 1, -7_000));
        assert_eq!(app.dues[0].due.paid, -7_000);

        // A bad correction is refused and leaves the payment as it was.
        app.start_edit_payment(1);
        app.pay_form.date = "1970-02-30".into();
        app.record_payment();
        assert!(failed(&app));
        assert_eq!(app.editing_payment, Some(1));
        assert_eq!(app.payments[0].amount, -7_000);

        app.undo_payment(1);
        assert!(!failed(&app));
        assert_eq!(app.editing_payment, None);
        assert_eq!((app.balance, app.payments.len(), app.dues[0].due.paid), (100_000, 0, 0));
    }

    #[test]
    fn contracts_can_be_renamed_and_deleted_from_the_window() {
        let mut app = app();
        app.start_rename(1);
        assert_eq!(app.contract_text, "Rent");
        app.contract_text = "Flat rent".into();
        app.save_contract();
        assert!(!failed(&app));
        assert_eq!((app.contracts.len(), app.contracts[0].description.as_str()), (2, "Flat rent"));
        assert_eq!(app.renaming, None);

        app.delete_contract(1); // in use
        assert!(failed(&app));
        app.contract_text = "Spare".into();
        app.save_contract();
        app.delete_contract(3);
        assert!(!failed(&app));
        assert_eq!(app.contracts.len(), 2);
    }

    #[test]
    fn bad_input_is_reported_and_stores_nothing() {
        let mut app = app();
        let try_due = |app: &mut App, contract, amount: &str, date: &str| {
            app.due_form = EntryForm { contract, amount: amount.into(), date: date.into(), ..EntryForm::new(TODAY) };
            app.add_due();
            failed(app)
        };
        assert!(try_due(&mut app, None, "5", "2027-01-01"));
        assert!(try_due(&mut app, Some(1), "-5", "2027-01-01"));
        assert!(try_due(&mut app, Some(1), "5.123", "2027-01-01"));
        assert!(try_due(&mut app, Some(1), "5", "2027-02-30"));
        assert!(try_due(&mut app, Some(1), "", "2027-01-01"));
        assert_eq!(app.dues.len(), 4);

        app.balance_text = "lots".into();
        app.set_balance();
        assert!(failed(&app));
        app.contract_text = "  ".into();
        app.save_contract();
        assert!(failed(&app));
        assert_eq!((app.balance, app.contracts.len()), (100_000, 2));
    }
}
