use stock as s;
use window as w;
fn crop(p:&s::Pixmap, left:usize,width:usize)->Vec<u8>{p.data()[left*4..(left+width)*4].to_vec()}
#[test]
fn compact_typed_source_keeps_canonical_geometry_at_collapsed_capture_rect() {
 let mut full_source=s::Pixmap::new(23,1).unwrap();for (i,p) in full_source.pixels_mut().iter_mut().enumerate(){*p=s::Color::from_rgba8(i as u8*7,113,19,173).premultiply().to_color_u8();}
 let mut full=s::Pixmap::new(16777249,1).unwrap();full.fill(s::Color::from_rgba8(37,93,171,113));
 let region=w::IntRect::from_xywh(16777216,0,1,1).unwrap();let mut actual=crop(&full,16777216,1);let captured=crop(&full_source,2,1);
 assert!(w::PixmapRef::from_bytes(&captured,23,1).is_none(),"genuine compact capture cannot be a canonical PixmapRef");
 full.draw_pixmap(16777214,0,full_source.as_ref(),&s::PixmapPaint{opacity:0.37,..Default::default()},s::Transform::identity(),None);
 let expected=crop(&full,16777216,1);
 let mut dst=w::WindowPixmap::new(&mut actual,16777249,1,region,w::WindowBudget::new(usize::MAX)).unwrap();
 let plan=dst.plan_nearest_layer(16777214,0,23,1,w::WindowBudget::new(usize::MAX)).unwrap().unwrap();let footprint=plan.source_window();let captured=crop(&full_source,footprint.left() as usize,footprint.width() as usize);
 println!("TYPED_GREEN footprint={footprint:?} lanes={} gathers={} planning_bytes={}",plan.retained_lanes(),plan.gather_calls(),plan.planning_bytes());
 dst.draw_nearest_layer(&plan,w::WindowSourceRef::new(&captured,23,1,footprint).unwrap(),0.37,w::BlendMode::SourceOver).unwrap();
 let changed=actual.iter().zip(&expected).filter(|(a,b)|a!=b).count();println!("TYPED_GREEN differing_bytes={changed} canonical_source_pixels=23 supplied_pixels=1");
 assert_eq!(actual,expected,"typed compact geometry preserves stock phase");
}
