use window::*;
fn area() -> IntRect { IntRect::from_xywh(7, 3, 17, 13).unwrap() }
fn budget() -> WindowBudget { WindowBudget::new(usize::MAX) }
fn plan(bytes: &mut [u8]) -> NearestLayerPlan {
    WindowPixmap::new(bytes,64,32,area(),budget()).unwrap().plan_nearest_layer(2,1,32,20,budget()).unwrap().unwrap()
}
fn reject(bytes: &mut [u8], p: &NearestLayerPlan, width:u32,height:u32,r:IntRect) {
    let before=bytes.to_vec(); let src=vec![0;r.width() as usize*r.height() as usize*4];
    let input=WindowSourceRef::new(&src,width,height,r).unwrap();
    assert_eq!(WindowPixmap::new(bytes,64,32,area(),budget()).unwrap().draw_nearest_layer(p,input,1.,BlendMode::SourceOver),Err(WindowError::ForeignSource));
    assert_eq!(bytes,before);
}
#[test]
fn every_missing_source_edge_and_foreign_canvas_reject_without_write() {
 let mut bytes=vec![37;17*13*4];let p=plan(&mut bytes);let r=p.source_window();
 let edges=[IntRect::from_ltrb(r.left()+1,r.top(),r.right(),r.bottom()).unwrap(),IntRect::from_ltrb(r.left(),r.top()+1,r.right(),r.bottom()).unwrap(),IntRect::from_ltrb(r.left(),r.top(),r.right()-1,r.bottom()).unwrap(),IntRect::from_ltrb(r.left(),r.top(),r.right(),r.bottom()-1).unwrap()];
 for edge in edges {reject(&mut bytes,&p,32,20,edge)}
 reject(&mut bytes,&p,33,20,r);reject(&mut bytes,&p,32,21,r);
 let src=vec![0;r.width() as usize*r.height() as usize*4];let input=WindowSourceRef::new(&src,32,20,r).unwrap();let before=bytes.clone();
 assert_eq!(WindowPixmap::new(&mut bytes,65,32,area(),budget()).unwrap().draw_nearest_layer(&p,input,1.,BlendMode::SourceOver),Err(WindowError::ForeignSource));
 assert_eq!(bytes,before);
 assert_eq!(WindowPixmap::new(&mut bytes,64,32,area(),budget()).unwrap().draw_nearest_layer(&p,input,1.,BlendMode::Multiply),Err(WindowError::UnsupportedBlend));assert_eq!(bytes,before);
 assert_eq!(WindowSourceRef::new(&src[..src.len()-1],32,20,r),Err(WindowError::InvalidBacking));assert_eq!(bytes,before);
}
#[test]
fn planning_geometry_budget_and_each_reserve_fail_before_write() {
 let mut bytes=vec![37;17*13*4];let before=bytes.clone();let p=plan(&mut bytes);
 let dst=WindowPixmap::new(&mut bytes,64,32,area(),budget()).unwrap();
 assert!(matches!(dst.plan_nearest_layer(2,1,32,20,WindowBudget::new(p.planning_bytes()-1)),Err(WindowError::BudgetExceeded{..})));
 for (x,y,w,h) in [(i32::MAX,0,32,20),(0,i32::MAX,32,20),(0,0,0,20),(0,0,32,0),(0,0,536870912,1),(0,0,65536,65536)] { assert!(matches!(dst.plan_nearest_layer(x,y,w,h,budget()),Err(WindowError::InvalidGeometry))); }
 drop(dst); assert_eq!(bytes,before);
 for n in 0..3 {
  let dst=WindowPixmap::new(&mut bytes,64,32,area(),budget()).unwrap();
  window_scratch_stats::fail_allocation_after(n);
  assert!(matches!(dst.plan_nearest_layer(2,1,32,20,budget()),Err(WindowError::AllocationFailed)),"reserve {n}");
  drop(dst);assert_eq!(bytes,before);window_scratch_stats::reset();
 }
 let r=p.source_window();
 assert!(matches!(WindowSource::new(32,20,r,WindowBudget::new(0)),Err(WindowError::BudgetExceeded{..})));
 window_scratch_stats::fail_allocation_after(0);assert!(matches!(WindowSource::new(32,20,r,budget()),Err(WindowError::AllocationFailed)));window_scratch_stats::reset();assert_eq!(bytes,before);
}
#[test]
fn compact_planning_payload_and_exact_gather_counters() {
 let mut bytes=vec![0;17*3*4]; let r=IntRect::from_xywh(16378,5,17,3).unwrap();
 window_scratch_stats::reset();
 let dst=WindowPixmap::new(&mut bytes,24580,19,r,budget()).unwrap();
 let p=dst.plan_nearest_layer(-3,0,24570,19,budget()).unwrap().unwrap();
 assert_eq!(p.retained_lanes(),51);assert!(p.gather_calls()>=9);
 let (allocs,row_bytes,max)=window_scratch_stats::read();assert_eq!(allocs,4);assert_eq!(row_bytes,2*8191*5);assert_eq!(max,8191*5);
 println!("COUNTERS planning_bytes={} retained_lanes={} gather_calls={} row_allocations={} cumulative_row_bytes={} max_single_row_bytes={} source_window={:?} canonical_source_pixels={} compact_source_pixels={}",p.planning_bytes(),p.retained_lanes(),p.gather_calls(),allocs,row_bytes,max,p.source_window(),24570*19,p.source_window().width()*p.source_window().height());
}

#[test]
fn source_constructors_reject_unrepresentable_canonical_canvas_before_allocation() {
 let capture=IntRect::from_xywh(0,0,1,1).unwrap();
 assert_eq!(WindowSourceRef::new(&[0;4],1,0x80000000,capture),Err(WindowError::InvalidGeometry));
 assert!(matches!(WindowSource::new(1,0x80000000,capture,budget()),Err(WindowError::InvalidGeometry)));
}
#[test]
fn public_paint_types_keep_send_and_sync() {
 fn send_sync<T:Send+Sync>(){}
 send_sync::<Pattern<'static>>();send_sync::<Shader<'static>>();send_sync::<Paint<'static>>();
 send_sync::<WindowSource>();send_sync::<WindowSourceRef<'static>>();send_sync::<NearestLayerPlan>();
}

#[test]
fn no_retained_store_and_stock_tiny_rect_refusal_are_noops() {
 let mut bytes=vec![37;17*13*4];let before=bytes.clone();
 let dst=WindowPixmap::new(&mut bytes,64,32,area(),budget()).unwrap();
 assert!(dst.plan_nearest_layer(60,30,2,1,budget()).unwrap().is_none());
 assert!(dst.plan_nearest_layer(-20,-20,2,1,budget()).unwrap().is_none());drop(dst);assert_eq!(bytes,before);
 let mut pixel=vec![37;4];let before=pixel.clone();let r=IntRect::from_xywh(16777216,0,1,1).unwrap();
 let dst=WindowPixmap::new(&mut pixel,16777249,1,r,budget()).unwrap();
 assert!(dst.plan_nearest_layer(16777216,0,1,1,budget()).unwrap().is_none());drop(dst);assert_eq!(pixel,before);
}
