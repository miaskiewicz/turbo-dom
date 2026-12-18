#include <node.h>
#include <node_version.h>
#include <v8.h>
#include <v8-version.h>

namespace turbo_dom_promise_host {
using v8::Context;
using v8::Function;
using v8::FunctionCallbackInfo;
using v8::Integer;
using v8::Isolate;
using v8::Local;
using v8::Object;
using v8::Promise;
using v8::String;
using v8::Value;

void Noop(const FunctionCallbackInfo<Value>& args) {}

bool SpeciesFree(Local<Context> context) {
  Isolate* isolate = Isolate::GetCurrent();
  v8::TryCatch caught(isolate);
  Local<Promise::Resolver> resolver;
  if (!Promise::Resolver::New(context).ToLocal(&resolver)) return false;
  Local<Promise> promise = resolver->GetPromise();
  if (!promise->DefineOwnProperty(context,
          String::NewFromUtf8Literal(isolate, "constructor"),
          Integer::New(isolate, 1)).FromMaybe(false)) return false;
  Local<Function> noop;
  if (!Function::New(context, Noop).ToLocal(&noop)) return false;
  Local<Promise> result;
  return promise->Then(context, noop, noop).ToLocal(&result) &&
      !caught.HasCaught();
}

void Attach(const FunctionCallbackInfo<Value>& args) {
  Isolate* isolate = args.GetIsolate();
  if (args.Length() != 3 || !args[0]->IsPromise() ||
      !args[1]->IsFunction() || !args[2]->IsFunction()) {
    isolate->ThrowException(v8::Exception::TypeError(
        String::NewFromUtf8Literal(isolate,
            "Expected a native Promise and two functions")));
    return;
  }
  Local<Promise> result;
  if (!args[0].As<Promise>()->Then(isolate->GetCurrentContext(),
          args[1].As<Function>(), args[2].As<Function>()).ToLocal(&result)) return;
  args.GetReturnValue().Set(result);
}

bool DefineExport(Local<Context> context, Local<Object> exports,
    Local<String> name, Local<Value> value) {
  const auto attributes = static_cast<v8::PropertyAttribute>(
      v8::ReadOnly | v8::DontDelete);
  const v8::Maybe<bool> result =
      exports->DefineOwnProperty(context, name, value, attributes);
  if (result.IsNothing()) return false;
  if (result.FromJust()) return true;
  Isolate::GetCurrent()->ThrowException(v8::Exception::TypeError(
      String::NewFromUtf8Literal(Isolate::GetCurrent(),
          "Cannot initialize Promise host exports")));
  return false;
}

void Initialize(Local<Object> exports, Local<Value> module,
    Local<Context> context, void*) {
  Isolate* isolate = Isolate::GetCurrent();
  const bool supported = SpeciesFree(context);
  if (!DefineExport(context, exports,
          String::NewFromUtf8Literal(isolate, "apiVersion"),
          Integer::New(isolate, 1))) return;
  if (!DefineExport(context, exports,
          String::NewFromUtf8Literal(isolate, "nodeModuleVersion"),
          Integer::New(isolate, NODE_MODULE_VERSION))) return;
  if (!DefineExport(context, exports,
          String::NewFromUtf8Literal(isolate, "speciesFree"),
          v8::Boolean::New(isolate, supported))) return;
  if (supported) {
    Local<Function> attach;
    if (!Function::New(context, Attach).ToLocal(&attach)) return;
    attach->SetName(String::NewFromUtf8Literal(isolate, "attach"));
    if (!DefineExport(context, exports,
            String::NewFromUtf8Literal(isolate, "attach"), attach)) return;
  }
}
NODE_MODULE_CONTEXT_AWARE(NODE_GYP_MODULE_NAME, Initialize)
}  // namespace turbo_dom_promise_host
