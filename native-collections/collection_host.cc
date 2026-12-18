#include <node.h>
#include <node_version.h>
#include <v8.h>
namespace turbo_dom_collection_host {
using namespace v8;
struct HostState {};
void Cleanup(void* state){delete static_cast<HostState*>(state);}
Local<String> Text(Isolate* isolate,const char* text) {return String::NewFromUtf8(isolate,text).ToLocalChecked();}
void Failure(Isolate* isolate,const char* text) {isolate->ThrowException(Exception::TypeError(Text(isolate,text)));}
template<typename T>
MaybeLocal<Value> Dispatch(const PropertyCallbackInfo<T>& info,const char* operation,Local<Value> key,Local<Value> value) {
 Isolate* isolate=info.GetIsolate();
 Local<Value> args[]={Text(isolate,operation),key,value};
 Local<Object> holder=info.HolderV2();
 if(holder->InternalFieldCount()!=2){Failure(isolate,"Invalid native collection holder");return {};}
 Local<Data> dispatcher=holder->GetInternalField(1);
 if(!dispatcher->IsValue()||!dispatcher.As<Value>()->IsFunction()){Failure(isolate,"Invalid native collection dispatcher");return {};}
 return dispatcher.As<Function>()->Call(isolate->GetCurrentContext(),holder,3,args);
}
template<typename T> MaybeLocal<Value> Read(const PropertyCallbackInfo<T>& info,const char* operation,Local<Value> key) {
 return Dispatch(info,operation,key,Undefined(info.GetIsolate()));
}
template<typename T> bool RealOwn(Local<Name> key,const PropertyCallbackInfo<T>& info) {
 return info.HolderV2()->HasRealNamedProperty(info.GetIsolate()->GetCurrentContext(),key).FromMaybe(false);
}
Intercepted Getter(Local<Name> key,const PropertyCallbackInfo<Value>& info) {
 if(RealOwn(key,info))return Intercepted::kNo;
 Local<Value> result;if(!Read(info,"get",key).ToLocal(&result))return Intercepted::kYes;
 if(result->IsUndefined())return Intercepted::kNo;
 info.GetReturnValue().Set(result);return Intercepted::kYes;
}
Intercepted Query(Local<Name> key,const PropertyCallbackInfo<Integer>& info) {
 if(RealOwn(key,info))return Intercepted::kNo;
 Isolate* isolate=info.GetIsolate();Local<Value> result;
 if(!Read(info,"query",key).ToLocal(&result))return Intercepted::kYes;
 if(result->IsUndefined())return Intercepted::kNo;
 if(!result->IsObject()){Failure(isolate,"Invalid collection query");return Intercepted::kYes;}
 Local<Context> context=isolate->GetCurrentContext();int flags=0;
 const char* names[]={"writable","enumerable","configurable"};const int bits[]={ReadOnly,DontEnum,DontDelete};
 for(int i=0;i<3;i++){Local<Value> field;if(!result.As<Object>()->Get(context,Text(isolate,names[i])).ToLocal(&field))return Intercepted::kYes;if(!field->IsTrue())flags|=bits[i];}
 info.GetReturnValue().Set(flags);return Intercepted::kYes;
}
Intercepted Descriptor(Local<Name> key,const PropertyCallbackInfo<Value>& info) {
 if(RealOwn(key,info))return Intercepted::kNo;
 Local<Value> result;if(!Read(info,"descriptor",key).ToLocal(&result))return Intercepted::kYes;
 if(result->IsUndefined())return Intercepted::kNo;
 if(!result->IsObject()){Failure(info.GetIsolate(),"Invalid collection descriptor");return Intercepted::kYes;}
 info.GetReturnValue().Set(result);return Intercepted::kYes;
}
Intercepted Mutation(Local<Name> key,Local<Value> value,const PropertyCallbackInfo<void>& info,const char* operation) {
 if(RealOwn(key,info))return Intercepted::kNo;
 Local<Value> result;if(!Dispatch(info,operation,key,value).ToLocal(&result))return Intercepted::kYes;
 if(result->IsUndefined())return Intercepted::kNo;
 if(!result->IsBoolean()){Failure(info.GetIsolate(),"Invalid collection mutation");return Intercepted::kYes;}
 // DOM-DEVIATION:htmlcollection-native-mutation-quirks: a boolean is the recorded quiet result of a rejected readonly mutation.
 if(info.ShouldThrowOnError())Failure(info.GetIsolate(),"Cannot modify a readonly collection property");
 else info.GetReturnValue().Set(result->IsTrue());
 return Intercepted::kYes;
}
Intercepted Setter(Local<Name> key,Local<Value> value,const PropertyCallbackInfo<void>& info) {return Mutation(key,value,info,"set");}
Intercepted Definer(Local<Name> key,const PropertyDescriptor& desc,const PropertyCallbackInfo<void>& info) {
 Isolate* isolate=info.GetIsolate();Local<Context> context=isolate->GetCurrentContext();Local<Object> value=Object::New(isolate);
 if(!value->SetPrototypeV2(context,Null(isolate)).FromMaybe(false))return Intercepted::kYes;
 auto field=[&](const char* name,Local<Value> item){return value->DefineOwnProperty(context,Text(isolate,name),item).FromMaybe(false);};
 if(desc.has_value()&&!field("value",desc.value()))return Intercepted::kYes;
 if(desc.has_writable()&&!field("writable",Boolean::New(isolate,desc.writable())))return Intercepted::kYes;
 if(desc.has_get()&&!field("get",desc.get()))return Intercepted::kYes;
 if(desc.has_set()&&!field("set",desc.set()))return Intercepted::kYes;
 if(desc.has_enumerable()&&!field("enumerable",Boolean::New(isolate,desc.enumerable())))return Intercepted::kYes;
 if(desc.has_configurable()&&!field("configurable",Boolean::New(isolate,desc.configurable())))return Intercepted::kYes;
 return Mutation(key,value,info,"define");
}
Intercepted Deleter(Local<Name> key,const PropertyCallbackInfo<Boolean>& info) {
 if(RealOwn(key,info))return Intercepted::kNo;
 Local<Value> result;if(!Read(info,"delete",key).ToLocal(&result))return Intercepted::kYes;
 if(result->IsUndefined())return Intercepted::kNo;
 if(!result->IsBoolean()){Failure(info.GetIsolate(),"Invalid collection delete");return Intercepted::kYes;}
 if(result->IsFalse()&&info.ShouldThrowOnError())Failure(info.GetIsolate(),"Cannot delete a collection property");
 else info.GetReturnValue().Set(result->IsTrue());
 return Intercepted::kYes;
}
void Enumerate(const PropertyCallbackInfo<Array>& info,const char* operation) {
 Local<Value> result;if(!Read(info,operation,Undefined(info.GetIsolate())).ToLocal(&result))return;
 if(!result->IsArray()||result->IsProxy()){Failure(info.GetIsolate(),"Invalid collection names");return;}
 Local<Array> names=result.As<Array>();Local<Context> context=info.GetIsolate()->GetCurrentContext();
 const bool indexed=operation[0]=='i';
 for(uint32_t i=0;i<names->Length();i++){
  Local<Value> key;if(!names->Get(context,i).ToLocal(&key))return;
  if(indexed?(!key->IsUint32()||key.As<Uint32>()->Value()==UINT32_MAX):!key->IsString()){Failure(info.GetIsolate(),"Invalid collection enumeration key");return;}
 }
 info.GetReturnValue().Set(names);
}
void Names(const PropertyCallbackInfo<Array>& info){Enumerate(info,"names");}
void Indices(const PropertyCallbackInfo<Array>& info){Enumerate(info,"indices");}
Local<Name> Index(Isolate* isolate,uint32_t index){return Integer::NewFromUnsigned(isolate,index)->ToString(isolate->GetCurrentContext()).ToLocalChecked();}
Intercepted IndexGetter(uint32_t key,const PropertyCallbackInfo<Value>& info){return Getter(Index(info.GetIsolate(),key),info);}
Intercepted IndexQuery(uint32_t key,const PropertyCallbackInfo<Integer>& info){return Query(Index(info.GetIsolate(),key),info);}
Intercepted IndexDescriptor(uint32_t key,const PropertyCallbackInfo<Value>& info){return Descriptor(Index(info.GetIsolate(),key),info);}
Intercepted IndexSetter(uint32_t key,Local<Value> value,const PropertyCallbackInfo<void>& info){return Setter(Index(info.GetIsolate(),key),value,info);}
Intercepted IndexDefiner(uint32_t key,const PropertyDescriptor& desc,const PropertyCallbackInfo<void>& info){return Definer(Index(info.GetIsolate(),key),desc,info);}
Intercepted IndexDeleter(uint32_t key,const PropertyCallbackInfo<Boolean>& info){return Deleter(Index(info.GetIsolate(),key),info);}
void Create(const FunctionCallbackInfo<Value>& args) {
 Isolate* isolate=args.GetIsolate();Local<Context> context=isolate->GetCurrentContext();
 if(args.Length()!=2||!(args[0]->IsObject()||args[0]->IsNull())||!args[1]->IsFunction()){Failure(isolate,"Expected collection prototype and private dispatcher");return;}
 Local<ObjectTemplate> shape=ObjectTemplate::New(isolate);
 shape->SetInternalFieldCount(2);
 shape->SetHandler(NamedPropertyHandlerConfiguration(Getter,Setter,Query,Deleter,Names,Definer,Descriptor,args.Data(),PropertyHandlerFlags::kOnlyInterceptStrings));
 shape->SetHandler(IndexedPropertyHandlerConfiguration(IndexGetter,IndexSetter,IndexQuery,IndexDeleter,Indices,IndexDefiner,IndexDescriptor,args.Data()));
 Local<Object> object;if(!shape->NewInstance(context).ToLocal(&object))return;
 object->SetInternalField(0,args.Data());
 object->SetInternalField(1,args[1]);
 if(!object->SetPrototypeV2(context,args[0]).FromMaybe(false))return;
 args.GetReturnValue().Set(object);
}
void IsNative(const FunctionCallbackInfo<Value>& args) {
 bool valid=args.Length()==1&&args[0]->IsObject()&&args[0].As<Object>()->InternalFieldCount()==2;
 if(valid){Local<Data> field=args[0].As<Object>()->GetInternalField(0);valid=field->IsValue()&&field.As<Value>()->IsExternal()&&field.As<External>()->Value()==args.Data().As<External>()->Value();}
 args.GetReturnValue().Set(valid);
}
bool Export(Local<Object> exports,Local<Context> context,const char* name,Local<Value> value) {
 auto result=exports->DefineOwnProperty(context,Text(Isolate::GetCurrent(),name),value,static_cast<PropertyAttribute>(ReadOnly|DontDelete));
 if(result.IsNothing())return false;
 if(!result.FromJust()){Failure(Isolate::GetCurrent(),"Cannot initialize native collection exports");return false;}
 return true;
}
void Initialize(Local<Object> exports,Local<Value>,Local<Context> context,void*) {
 Isolate* isolate=Isolate::GetCurrent();auto* state=new HostState();node::AddEnvironmentCleanupHook(isolate,Cleanup,state);Local<External> brand=External::New(isolate,state);
 if(!Export(exports,context,"apiVersion",Integer::New(isolate,2)))return;
 if(!Export(exports,context,"nodeModuleVersion",Integer::New(isolate,NODE_MODULE_VERSION)))return;
 if(!Export(exports,context,"create",Function::New(context,Create,brand).ToLocalChecked()))return;
 if(!Export(exports,context,"isNative",Function::New(context,IsNative,brand).ToLocalChecked()))return;
}
NODE_MODULE_CONTEXT_AWARE(NODE_GYP_MODULE_NAME,Initialize)
}
