use stock as s;
use window as w;
fn r(x:i32,y:i32,width:u32,height:u32)->w::IntRect{w::IntRect::from_xywh(x,y,width,height).unwrap()}
fn budget()->w::WindowBudget{w::WindowBudget::new(usize::MAX)}
fn crop(p:&s::Pixmap,area:w::IntRect)->Vec<u8>{let mut out=Vec::new();for y in area.top()..area.bottom(){let start=(y as usize*p.width() as usize+area.left() as usize)*4;out.extend_from_slice(&p.data()[start..start+area.width() as usize*4]);}out}
fn fill_compact(data:&mut[u8],width:u32,height:u32,area:w::IntRect,color:w::Color){let mut dst=w::WindowPixmap::new(data,width,height,area,budget()).unwrap();let mut paint=w::Paint::default();paint.set_color(color);dst.fill_rect(w::Rect::from_xywh(0.,0.,width as f32,height as f32).unwrap(),&paint,w::Transform::identity(),None);}
fn render_child(data:&mut[u8],area:w::IntRect){let mut dst=w::WindowPixmap::new(data,45,39,area,budget()).unwrap();let mut paint=w::Paint::default();paint.set_color_rgba8(213,25,37,173);paint.anti_alias=true;dst.fill_path(&w::PathBuilder::from_circle(23.25,19.5,17.375).unwrap(),&paint,w::FillRule::Winding,w::Transform::identity(),None);let mut mask=w::WindowMask::new(45,39,area,budget()).unwrap();mask.fill_path(&w::PathBuilder::from_rect(w::Rect::from_xywh(12.25,8.5,9.75,18.375).unwrap()),w::FillRule::Winding,true,w::Transform::identity());mask.invert();dst.apply_window_mask(&mask).unwrap();}
#[test]
fn genuine_compact_nested_masked_sourceover_and_destinationout(){
for outer_out in [false,true]{for inner_out in [false,true]{
 let root_area=r(17,19,31,27);let mut full=s::Pixmap::new(128,96).unwrap();full.fill(s::Color::from_rgba8(37,93,171,113));let mut root=crop(&full,root_area);
 let outer_plan=w::WindowPixmap::new(&mut root,128,96,root_area,budget()).unwrap().plan_nearest_layer(-7,9,96,73,budget()).unwrap().unwrap();let middle_area=outer_plan.source_window();
 let mut middle=w::WindowSource::new(96,73,middle_area,budget()).unwrap();fill_compact(middle.data_mut(),96,73,middle_area,w::Color::from_rgba8(23,79,13,113));
 let inner_plan=w::WindowPixmap::new(middle.data_mut(),96,73,middle_area,budget()).unwrap().plan_nearest_layer(20,13,45,39,budget()).unwrap().unwrap();let child_area=inner_plan.source_window();let mut child=w::WindowSource::new(45,39,child_area,budget()).unwrap();render_child(child.data_mut(),child_area);
 let mut child_full=s::Pixmap::new(45,39).unwrap();let mut sp=s::Paint::default();sp.set_color_rgba8(213,25,37,173);sp.anti_alias=true;child_full.fill_path(&s::PathBuilder::from_circle(23.25,19.5,17.375).unwrap(),&sp,s::FillRule::Winding,s::Transform::identity(),None);let mut mask=s::Mask::new(45,39).unwrap();mask.fill_path(&s::PathBuilder::from_rect(s::Rect::from_xywh(12.25,8.5,9.75,18.375).unwrap()),s::FillRule::Winding,true,s::Transform::identity());mask.invert();child_full.apply_mask(&mask);assert_eq!(child.as_ref(),w::WindowSourceRef::new(&crop(&child_full,child_area),45,39,child_area).unwrap());
 let mut middle_full=s::Pixmap::new(96,73).unwrap();middle_full.fill(s::Color::from_rgba8(23,79,13,113));middle_full.draw_pixmap(20,13,child_full.as_ref(),&s::PixmapPaint{opacity:0.37,blend_mode:if inner_out{s::BlendMode::DestinationOut}else{s::BlendMode::SourceOver},..s::PixmapPaint::default()},s::Transform::identity(),None);
 w::WindowPixmap::new(middle.data_mut(),96,73,middle_area,budget()).unwrap().draw_nearest_layer(&inner_plan,child.as_ref(),0.37,if inner_out{w::BlendMode::DestinationOut}else{w::BlendMode::SourceOver}).unwrap();assert_eq!(middle.as_ref(),w::WindowSourceRef::new(&crop(&middle_full,middle_area),96,73,middle_area).unwrap());
 full.draw_pixmap(-7,9,middle_full.as_ref(),&s::PixmapPaint{opacity:0.37,blend_mode:if outer_out{s::BlendMode::DestinationOut}else{s::BlendMode::SourceOver},..s::PixmapPaint::default()},s::Transform::identity(),None);
 w::WindowPixmap::new(&mut root,128,96,root_area,budget()).unwrap().draw_nearest_layer(&outer_plan,middle.as_ref(),0.37,if outer_out{w::BlendMode::DestinationOut}else{w::BlendMode::SourceOver}).unwrap();assert_eq!(root,crop(&full,root_area));
}}
}
