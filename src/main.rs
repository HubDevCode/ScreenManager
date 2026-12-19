use eframe::egui;
use serde::Deserialize;
use std::{process::Command, time::{Duration, Instant}};

#[derive(Clone, Debug, Default)]
struct Monitor {
    name: String,
    description: String,
    resolution: String,
    refresh: f64,
    x: i32,
    y: i32,
    scale: f64,
    enabled: bool,
    modes: Vec<String>,
}

#[derive(Deserialize)]
struct HyprMonitor {
    name: String,
    #[serde(default)] description: String,
    #[serde(default)] width: i32,
    #[serde(default)] height: i32,
    #[serde(default, rename="refreshRate", alias="refresh_rate")] refresh_rate: f64,
    #[serde(default)] x: i32,
    #[serde(default)] y: i32,
    #[serde(default = "one")] scale: f64,
    #[serde(default, rename="availableModes")] available_modes: Vec<String>,
}
fn one() -> f64 { 1.0 }

#[derive(Deserialize)]
struct NiriOutputs(std::collections::BTreeMap<String, serde_json::Value>);

#[derive(Default)]
struct App {
    compositor: String,
    monitors: Vec<Monitor>,
    selected: Option<usize>,
    draft: Option<Monitor>,
    notice: String,
    last_poll: Option<Instant>,
    english: bool,
    drag_total: egui::Vec2,
}

fn tr<'a>(english: bool, italian: &'a str, english_text: &'a str) -> &'a str {
    if english { english_text } else { italian }
}

fn command(program: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(program).args(args).output().map_err(|e| format!("Avvio di {program}: {e}"))?;
    if !out.status.success() { return Err(String::from_utf8_lossy(&out.stderr).trim().to_string()); }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

fn detect() -> String {
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() { "Hyprland".into() }
    else if std::env::var_os("NIRI_SOCKET").is_some() { "Niri".into() }
    else { "Non rilevato".into() }
}

fn read_monitors(compositor: &str) -> Result<Vec<Monitor>, String> {
    if compositor == "Hyprland" {
        let json = command("hyprctl", &["monitors", "-j"])?;
        let raw: Vec<HyprMonitor> = serde_json::from_str(&json).map_err(|e| e.to_string())?;
        return Ok(raw.into_iter().map(|m| Monitor { name:m.name, description:m.description,
            resolution:format!("{}x{}@{}",m.width,m.height,m.refresh_rate), refresh:m.refresh_rate,x:m.x,y:m.y,
            scale:m.scale,enabled:true,modes:m.available_modes.into_iter().map(|s|s.trim_end_matches("Hz").to_string()).collect() }).collect());
    }
    if compositor == "Niri" {
        let json = command("niri", &["msg", "--json", "outputs"])?;
        let raw: NiriOutputs = serde_json::from_str(&json).map_err(|e| e.to_string())?;
        return Ok(raw.0.into_iter().map(|(name,v)| {
            let current_idx=v["current_mode"].as_u64().map(|i|i as usize);
            let current=current_idx.and_then(|i|v["modes"].as_array()?.get(i));
            let label=|mode:&serde_json::Value| format!("{}x{}@{:.3}",mode["width"].as_u64().unwrap_or(0),mode["height"].as_u64().unwrap_or(0),mode["refresh_rate"].as_f64().unwrap_or(0.0)/1000.0);
            let resolution=current.map(label).unwrap_or_default();
            let modes:Vec<String>=v["modes"].as_array().into_iter().flatten().map(label).collect();
            let logical=&v["logical"];
            Monitor { name:name.clone(), description:format!("{} {}",v["make"].as_str().unwrap_or(""),v["model"].as_str().unwrap_or("")).trim().to_string(), resolution,
                refresh:current.and_then(|mode|mode["refresh_rate"].as_f64()).unwrap_or(0.0)/1000.0,
                x:logical["x"].as_i64().unwrap_or(0) as i32,
                y:logical["y"].as_i64().unwrap_or(0) as i32,
                scale:logical["scale"].as_f64().unwrap_or(1.0),enabled:current.is_some(),modes }
        }).collect());
    }
    Err("Avvia questa app dentro Hyprland o Niri.".into())
}

fn apply(compositor:&str,m:&Monitor)->Result<(),String>{
    if compositor=="Hyprland" {
        let spec=format!("{},{},{}x{},{}",m.name,m.resolution,m.x,m.y,m.scale);
        command("hyprctl", &["keyword","monitor",&spec])?;
    } else if compositor=="Niri" {
        if !m.resolution.is_empty(){command("niri", &["msg","output",&m.name,"mode",&m.resolution])?;}
        command("niri", &["msg","output",&m.name,"scale",&m.scale.to_string()])?;
        command("niri", &["msg","output",&m.name,"position","set",&m.x.to_string(),&m.y.to_string()])?;
    }
    Ok(())
}

impl App {
    fn refresh(&mut self) {
        self.compositor=detect();
        match read_monitors(&self.compositor) { Ok(m)=>{ self.monitors=m; if self.selected.is_some_and(|i|i>=self.monitors.len()){self.selected=None;} }, Err(e)=>self.notice=e }
    self.last_poll=Some(Instant::now());
    }
}

impl eframe::App for App {
    fn update(&mut self,ctx:&egui::Context,_:&mut eframe::Frame){
        let mut style=(*ctx.style()).clone();
        style.visuals.dark_mode=true;
        style.visuals.panel_fill=egui::Color32::from_rgb(15,18,26);
        style.visuals.window_fill=egui::Color32::from_rgb(20,24,34);
        style.visuals.extreme_bg_color=egui::Color32::from_rgb(11,14,21);
        style.visuals.widgets.inactive.bg_fill=egui::Color32::from_rgb(31,37,51);
        style.visuals.widgets.hovered.bg_fill=egui::Color32::from_rgb(43,53,71);
        style.visuals.widgets.active.bg_fill=egui::Color32::from_rgb(38,172,164);
        style.visuals.selection.bg_fill=egui::Color32::from_rgb(33,115,123);
        style.spacing.item_spacing=egui::vec2(10.0,9.0);
        ctx.set_style(style);
        if self.last_poll.is_none_or(|t|t.elapsed()>Duration::from_secs(2)){self.refresh();}
        ctx.request_repaint_after(Duration::from_millis(500));
        egui::TopBottomPanel::top("top").show(ctx,|ui|{
            ui.add_space(4.0);
            ui.horizontal(|ui|{
                let (logo,_)=ui.allocate_exact_size(egui::vec2(23.0,23.0),egui::Sense::hover());
                let p=ui.painter();
                p.rect_filled(egui::Rect::from_min_size(logo.min,egui::vec2(22.0,22.0)),6.0,egui::Color32::from_rgb(35,119,115));
                p.rect_filled(egui::Rect::from_min_size(logo.min+egui::vec2(5.0,5.0),egui::vec2(12.0,12.0)),3.0,egui::Color32::from_rgb(117,242,219));
                ui.label(egui::RichText::new("ScreenManager").size(21.0).strong().color(egui::Color32::from_rgb(229,236,245)));
                ui.separator();ui.label(egui::RichText::new("DISPLAY STUDIO").small().strong().color(egui::Color32::GRAY));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                    if ui.button(if self.english { "Italiano" } else { "English" }).clicked(){self.english=!self.english;}
                    if ui.button(tr(self.english,"Scansiona","Refresh")).clicked(){self.refresh();}
                    let (dot,_)=ui.allocate_exact_size(egui::vec2(9.0,9.0),egui::Sense::hover());
                    ui.painter().circle_filled(dot.center(),3.5,egui::Color32::from_rgb(83,220,204));
                    ui.label(egui::RichText::new(format!("{}  /  {} DISPLAY",self.compositor.to_uppercase(),self.monitors.len())).small().color(egui::Color32::from_rgb(83,220,204)));
                });
            });ui.add_space(4.0);
        });
        egui::SidePanel::left("list").resizable(false).exact_width(208.0).show(ctx,|ui|{
            ui.add_space(14.0);ui.label(egui::RichText::new(tr(self.english,"WORKSPACE","WORKSPACE")).small().strong().color(egui::Color32::GRAY));
            ui.label(egui::RichText::new(tr(self.english,"Schermi","Displays")).size(23.0).strong());ui.add_space(6.0);
            ui.label(format!("{} {}",self.monitors.len(),tr(self.english,"COLLEGATI","CONNECTED"))).on_hover_text(tr(self.english,"Rilevamento automatico attivo","Automatic detection is active"));ui.add_space(12.0);
            let monitor_views=self.monitors.clone();
            for (i,m) in monitor_views.iter().enumerate(){
                let selected=self.selected==Some(i);
                let color=if selected{egui::Color32::from_rgb(83,220,204)}else{egui::Color32::from_rgb(74,85,104)};
                let resp=ui.selectable_label(selected,format!("  {}\n    {} · {:.0} Hz",m.name,m.resolution,m.refresh));
                ui.painter().circle_filled(egui::pos2(resp.rect.left()+12.0,resp.rect.center().y),3.0,color);
                if resp.clicked(){self.selected=Some(i);self.draft=self.monitors.get(i).cloned();}
            }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min),|ui|{
                ui.label(egui::RichText::new(tr(self.english,"AGGIORNAMENTO LIVE · 2s","LIVE UPDATE · 2s")).size(10.0).color(egui::Color32::GRAY));
                ui.label(egui::RichText::new(tr(self.english,"CONNESSIONE ATTIVA","CONNECTED")).size(10.0).color(egui::Color32::from_rgb(83,220,204)));
            });
        });
        egui::SidePanel::right("settings").resizable(false).exact_width(245.0).show(ctx,|ui|{
            ui.add_space(14.0);
            if self.selected.is_some() && self.draft.is_none() {
                self.draft=self.selected.and_then(|i|self.monitors.get(i).cloned());
            }
            if let Some(m)=self.draft.as_mut(){
                ui.label(egui::RichText::new(tr(self.english,"PROPRIETÀ DISPLAY","DISPLAY SETTINGS")).small().strong().color(egui::Color32::GRAY));
                ui.add_space(10.0);ui.label(egui::RichText::new(&m.name).size(21.0).strong());
                ui.label(egui::RichText::new(&m.description).small().color(egui::Color32::GRAY));ui.add_space(18.0);
                ui.label(egui::RichText::new(tr(self.english,"RISOLUZIONE","RESOLUTION")).small().strong().color(egui::Color32::GRAY));
                egui::ComboBox::from_id_source("mode").selected_text(&m.resolution).width(205.0).show_ui(ui,|ui|{for mode in &m.modes {ui.selectable_value(&mut m.resolution,mode.clone(),mode);}});
                ui.add_space(12.0);ui.label(egui::RichText::new(tr(self.english,"POSIZIONE DESKTOP","DESKTOP POSITION")).small().strong().color(egui::Color32::GRAY));
                ui.horizontal(|ui|{ui.label("X");ui.add(egui::DragValue::new(&mut m.x).speed(10));ui.label("Y");ui.add(egui::DragValue::new(&mut m.y).speed(10));});
                ui.add_space(12.0);ui.label(egui::RichText::new(tr(self.english,"SCALA UI","UI SCALE")).small().strong().color(egui::Color32::GRAY));
                ui.add(egui::Slider::new(&mut m.scale,0.5..=3.0).step_by(0.05).suffix("×"));
                ui.add_space(12.0);ui.label(egui::RichText::new(tr(self.english,"FREQUENZA","REFRESH RATE")).small().strong().color(egui::Color32::GRAY));
                ui.label(format!("{:.2} Hz",m.refresh));ui.add_space(20.0);
                if ui.add_sized([ui.available_width(),40.0],egui::Button::new(egui::RichText::new(tr(self.english,"Applica modifiche","Apply changes")).strong().color(egui::Color32::WHITE)).fill(egui::Color32::from_rgb(26,139,133))).clicked(){
                    match apply(&self.compositor,m){
                        Ok(())=>{
                            self.notice=tr(self.english,"Modifiche applicate","Changes applied").into();
                            self.refresh();
                            self.draft=self.selected.and_then(|i|self.monitors.get(i).cloned());
                        },
                        Err(e)=>self.notice=e,
                    }
                }
            } else {
                ui.label(egui::RichText::new(tr(self.english,"NESSUN DISPLAY SELEZIONATO","NO DISPLAY SELECTED")).small().strong().color(egui::Color32::GRAY));
                ui.add_space(8.0);ui.label(tr(self.english,"Seleziona uno schermo per visualizzare e modificare le sue impostazioni.","Select a display to view and change its settings."));
            }
            if !self.notice.is_empty(){ui.add_space(12.0);ui.label(egui::RichText::new(&self.notice).small().color(egui::Color32::from_rgb(83,220,204)));}
        });
        egui::CentralPanel::default().show(ctx,|ui|{
            ui.add_space(12.0);
            ui.horizontal(|ui|{ui.label(egui::RichText::new(tr(self.english,"Disposizione","Layout")).size(23.0).strong());ui.label(egui::RichText::new(tr(self.english,"·  trascina gli schermi per riposizionarli","·  drag displays to reposition them")).small().color(egui::Color32::GRAY));});
            ui.add_space(8.0);
            let (rect,_)=ui.allocate_exact_size(ui.available_size(),egui::Sense::hover());
            let painter=ui.painter_at(rect);
            painter.rect_filled(rect,12.0,egui::Color32::from_rgb(12,15,22));
            let grid=egui::Color32::from_rgb(26,32,43);
            let mut gx=rect.left()+16.0;while gx<rect.right(){painter.line_segment([egui::pos2(gx,rect.top()),egui::pos2(gx,rect.bottom())],egui::Stroke::new(1.0,grid));gx+=24.0;}
            let mut gy=rect.top()+16.0;while gy<rect.bottom(){painter.line_segment([egui::pos2(rect.left(),gy),egui::pos2(rect.right(),gy)],egui::Stroke::new(1.0,grid));gy+=24.0;}
            let scale=0.12_f32;
            let monitor_views=self.monitors.clone();
            for (i,m) in monitor_views.iter().enumerate(){
                let w=(m.resolution.split('x').next().and_then(|s|s.parse::<f32>().ok()).unwrap_or(1920.0)*scale).clamp(112.0,270.0);
                let h=(m.resolution.split('x').nth(1).and_then(|s|s.split('@').next()).and_then(|s|s.parse::<f32>().ok()).unwrap_or(1080.0)*scale).clamp(76.0,185.0);
                let p=egui::pos2(rect.center().x+(m.x as f32*scale)-w/2.0,rect.center().y+(m.y as f32*scale)-h/2.0);
                let r=egui::Rect::from_min_size(p,egui::vec2(w,h));
                let active=self.selected==Some(i);
                painter.rect_filled(r.translate(egui::vec2(0.0,5.0)),10.0,egui::Color32::from_black_alpha(100));
                painter.rect_filled(r,10.0,if active{egui::Color32::from_rgb(25,75,78)}else{egui::Color32::from_rgb(27,34,47)});
                painter.rect_stroke(r,10.0,egui::Stroke::new(if active{2.0}else{1.0},if active{egui::Color32::from_rgb(83,220,204)}else{egui::Color32::from_rgb(68,82,102)}));
                painter.circle_filled(egui::pos2(r.center().x,r.top()+10.0),2.0,egui::Color32::from_rgb(83,220,204));
                painter.text(egui::pos2(r.center().x,r.center().y-7.0),egui::Align2::CENTER_CENTER,&m.name,egui::FontId::proportional(16.0),egui::Color32::WHITE);
                painter.text(egui::pos2(r.center().x,r.center().y+14.0),egui::Align2::CENTER_CENTER,format!("{}  ·  {:.0} Hz",m.resolution,m.refresh),egui::FontId::proportional(11.0),egui::Color32::from_rgb(157,171,191));
                let response=ui.interact(r,ui.id().with(i),egui::Sense::click_and_drag());
                if response.clicked() { self.selected=Some(i);self.draft=self.monitors.get(i).cloned(); }
                if response.drag_started(){self.drag_total=egui::Vec2::ZERO;}
                if response.dragged() {
                    if self.selected!=Some(i){self.selected=Some(i);self.draft=self.monitors.get(i).cloned();}
                    let delta=response.drag_delta()-self.drag_total;
                    self.drag_total=response.drag_delta();
                    if let Some(monitor)=self.monitors.get_mut(i) {
                        monitor.x+=(delta.x/scale).round() as i32;
                        monitor.y+=(delta.y/scale).round() as i32;
                    }
                    self.last_poll=Some(Instant::now());
                }
                if response.drag_stopped() {
                    self.drag_total=egui::Vec2::ZERO;
                    if let Some(monitor)=self.monitors.get(i).cloned() {
                        match apply(&self.compositor,&monitor) {
                            Ok(())=>self.notice=format!("{}: {}",tr(self.english,"Posizione aggiornata","Position updated"),monitor.name),
                            Err(e)=>self.notice=e,
                        }
                    }
                    self.refresh();
                }
            }
        });
    }
}

fn main()->eframe::Result<()> {
    let options=eframe::NativeOptions{viewport:egui::ViewportBuilder::default().with_inner_size([900.0,620.0]),..Default::default()};
    eframe::run_native("Screen Manager",options,Box::new(|_|{let mut app=App::default();app.refresh();Ok(Box::new(app))}))
}
