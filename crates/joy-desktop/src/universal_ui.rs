//! Draft editor for direct input routes. It does not sample the system keyboard.
use crate::locale::{source_label, tr};
use eframe::egui;
use joy_core::{
    Config, Control, Mode, State,
    advanced::{Direction, Settings},
    universal::{Key, MouseMotion, Route, Source},
};

pub fn show(
    ui: &mut egui::Ui,
    config: &mut Config,
    mode: Mode,
    active: bool,
    pads: [Option<State>; 2],
    base: [State; 2],
    preview_source: &mut Option<Source>,
    preview_value: &mut i32,
) {
    egui::CollapsingHeader::new(tr("Keyboard, mouse & extra outputs")).id_salt("Keyboard, mouse & extra outputs").show(ui,|ui| {
        let u=&mut config.universal;
        ui.horizontal(|ui| {
            ui.label(tr("Virtual controllers"));
            ui.add_enabled_ui(!active,|ui| {
                for count in 2..=4 {ui.selectable_value(&mut u.output_count,count,count.to_string());}
            });
        });
        if active {ui.label(tr("Disable emulation to change the controller count."));}
        ui.horizontal(|ui| {
            ui.label(tr("Mouse motion"));
            ui.selectable_value(&mut u.mouse_motion,MouseMotion::Cursor,tr("Cursor"));
            ui.add_enabled_ui(cfg!(windows),|ui|{ui.selectable_value(&mut u.mouse_motion,MouseMotion::RawRelative,tr("Raw relative (Windows)"));});
            ui.add_enabled_ui(cfg!(target_os="macos"),|ui|{ui.selectable_value(&mut u.mouse_motion,MouseMotion::RelativeEvents,tr("Relative events (macOS)"));});
        });
        ui.add(egui::Slider::new(&mut u.mouse_full_speed,100..=20000).logarithmic(true).text(tr("Mouse full speed")).suffix(if u.mouse_motion==MouseMotion::Cursor {tr(" px/s")}else if u.mouse_motion==MouseMotion::RelativeEvents {tr(" units/s")}else{tr(" counts/s")}));
        if u.mouse_motion==MouseMotion::RawRelative {
            ui.label(tr("Raw relative input ignores cursor position. Absolute devices are ignored."));
            if !cfg!(windows){ui.label(tr("Choose Cursor or Relative events on macOS."));}
        }
        if u.mouse_motion==MouseMotion::RelativeEvents {
            ui.label(tr("Relative events use macOS pointer deltas, not hardware raw counts."));
            if !cfg!(target_os="macos"){ui.label(tr("Choose Cursor or Raw relative on Windows."));}
        }
        let routes=&mut u.routes[mode.index()];
        let choices=Source::choices();
        let allowed_slots:Vec<u8>=match mode{Mode::P1=>vec![1],Mode::P2=>vec![2],_ =>(1..=u.output_count).collect()};
        let mut remove=None;
        for (i,route) in routes.iter_mut().enumerate(){
            ui.push_id(("universal_route",mode.index(),i),|ui|{
                ui.horizontal_wrapped(|ui|{
                    egui::ComboBox::from_id_salt("source").width(165.0).selected_text(source_label(route.source)).show_ui(ui,|ui|{
                        egui::ScrollArea::vertical().max_height(300.0).show(ui,|ui|{
                            for &source in &choices {ui.selectable_value(&mut route.source,source,source_label(source));}
                        });
                    });
                    egui::ComboBox::from_id_salt("slot").selected_text(format!("P{}",route.slot)).show_ui(ui,|ui|{
                        for &slot in &allowed_slots{ui.add_enabled_ui(route.source.desktop()||slot>2,|ui|{ui.selectable_value(&mut route.slot,slot,format!("P{slot}"));});}
                    });
                    egui::ComboBox::from_id_salt("target").selected_text(route.target.name()).show_ui(ui,|ui|{for c in Control::ALL{ui.selectable_value(&mut route.target,c,c.name());}});
                    if ui.button(tr("Remove binding")).clicked(){remove=Some(i);}
                });
                let kind=route.source.control().kind();let target_kind=route.target.kind();
                if (kind==2&&target_kind==0)||(kind==0&&target_kind==2){
                    ui.horizontal(|ui|{ui.label(tr("Direction"));for d in Direction::ALL{ui.selectable_value(&mut route.settings.direction,d,tr(d.name()));}});
                }
                if kind!=2&&target_kind==2{ui.add(egui::Slider::new(&mut route.settings.threshold,1..=100).suffix("%").text(tr("Press threshold")));}
                if kind==2&&target_kind!=2{ui.add(egui::Slider::new(&mut route.settings.strength,1..=100).suffix("%").text(tr("Output strength")));}
            });
            ui.separator();
        }
        if let Some(i)=remove{routes.remove(i);}
        let default_slot=if mode==Mode::P2{2}else{1};
        let next=Key::ALL.into_iter().map(Source::Key).find(|source|!routes.iter().any(|r|r.source==*source&&(mode==Mode::Split||r.slot==default_slot)));
        if ui.add_enabled(next.is_some()&&routes.len()<256,egui::Button::new(tr("Add binding"))).clicked()
            && let Some(source)=next {routes.push(Route{source,slot:default_slot,target:Control::A,settings:Settings::default()});}
        if ui.add_enabled(routes.is_empty(),egui::Button::new(tr("Add WASD + mouse layout"))).clicked(){
            let settings=|direction|Settings{direction,..Settings::default()};
            for (key,target,direction) in [(Key::W,Control::LY,Direction::Positive),(Key::S,Control::LY,Direction::Negative),(Key::A,Control::LX,Direction::Negative),(Key::D,Control::LX,Direction::Positive)]{
                routes.push(Route{source:Source::Key(key),slot:default_slot,target,settings:settings(direction)});
            }
            for (source,target) in [(Source::MouseX,Control::RX),(Source::MouseY,Control::RY),(Source::MouseButton(joy_core::universal::MouseButton::Left),Control::RT),(Source::MouseButton(joy_core::universal::MouseButton::Right),Control::LT),(Source::Key(Key::Space),Control::A)]{
                routes.push(Route{source,slot:default_slot,target,settings:Settings::default()});
            }
        }
        ui.label(tr("Use the gamepad editor for P1/P2 gamepad bindings. Extra gamepad routes target P3/P4."));
        ui.label(tr("In Split, clear a gamepad control from its base and hold layers before assigning it to P3/P4."));
        egui::CollapsingHeader::new(tr("Preview universal routing")).id_salt("Preview universal routing").show(ui,|ui|{
            let sources=config.universal.sources(mode);
            if preview_source.is_some_and(|s|!sources.contains(&s)){*preview_source=None;*preview_value=0;}
            let old=*preview_source;
            egui::ComboBox::from_id_salt("universal_preview").selected_text(preview_source.map(source_label).unwrap_or_else(||tr("None").into())).show_ui(ui,|ui|{
                ui.selectable_value(preview_source,None,tr("None"));
                for source in sources{ui.selectable_value(preview_source,Some(source),source_label(source));}
            });
            if old!=*preview_source{*preview_value=0;}
            let mut sample=std::collections::HashMap::new();
            if let Some(source)=*preview_source{
                if source.control().kind()==2{let mut pressed=*preview_value!=0;if ui.checkbox(&mut pressed,tr("Simulate press")).changed(){*preview_value=pressed as i32;}}
                else{ui.add(egui::Slider::new(preview_value,-32768..=32767).text(tr("Simulate axis")));}
                sample.insert(source,*preview_value);
            }
            if ui.button(tr("Neutral preview")).clicked(){*preview_value=0;sample.clear();}
            let outputs=joy_core::universal::combine(config,mode,base,pads,&sample);
            for (i,state) in outputs.iter().take(usize::from(config.universal.output_count)).enumerate(){
                let pressed=Control::BUTTONS.into_iter().filter(|c|state.pressed(*c)).map(|c|c.name()).collect::<Vec<_>>().join(" ");
                ui.label(format!("P{} · LX {} LY {} RX {} RY {} LT {} RT {} · {}",i+1,state.axes[0],state.axes[1],state.axes[2],state.axes[3],state.triggers[0],state.triggers[1],pressed));
            }
        });
    });
}
