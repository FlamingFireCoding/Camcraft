//! Pure-JS replacements for more built-ins that start a script function
//! (#8430): `Function.prototype.call` and `apply`, `Reflect.apply`,
//! `Map` and `Set` `forEach`, and `JSON.parse` with a reviver. Boa 0.21.1
//! does not count the steps of a function that a native built-in starts. It
//! counts a bound function that script code calls.
//!
//! The rule of `js_callbacks.rs` holds here too: a wrapper gives the value of
//! the native built-in, or it throws.
//!
//! Provenance: original JS from the public ECMAScript text (ECMA-262,
//! "Properties of the Function Prototype Object", `Reflect.apply`,
//! `Map.prototype.forEach`, `Set.prototype.forEach` and `JSON.parse`).

pub(crate) const CALL_GUARDS_JS: &str = r#"
(function () {
  "use strict";
  var _call = Function.prototype.call, _apply = Function.prototype.apply;
  // `apply` of `bind`, with both kept native: the bound function holds the
  // `this` and each argument, and the wrapper calls it directly.
  var _bindAll = _apply.bind(Function.prototype.bind);
  var _Object = Object, _String = String, _TypeError = TypeError, _RangeError = RangeError;
  var _isArray = Array.isArray, _floor = Math.floor, _keys = Object.keys;
  var _defineProperty = Object.defineProperty, _define = Reflect.defineProperty;
  // Not `delete`: in strict code it throws where the native parse goes on.
  var _delete = Reflect.deleteProperty;
  var _mapEntries = _call.bind(Map.prototype.entries);
  var _mapNext = _call.bind(Object.getPrototypeOf(new Map().entries()).next);
  var _setValues = _call.bind(Set.prototype.values);
  var _setNext = _call.bind(Object.getPrototypeOf(new Set().values()).next);
  var _parse = JSON.parse;
  var _descriptor = Object.getOwnPropertyDescriptor, _protoOf = Object.getPrototypeOf;
  var _hasOwn = _call.bind(Object.prototype.hasOwnProperty);
  var _maxArgs = 100000;
  function def(target, name, fn) {
    _defineProperty(fn, "name", { value: name, configurable: true });
    _defineProperty(target, name, { value: fn, writable: true, enumerable: false, configurable: true });
  }
  function isObject(v) {
    return v !== null && (typeof v === "object" || typeof v === "function");
  }
  function toLen(v) {
    var n = +v;
    if (!(n > 0)) return 0;
    return _floor(n);
  }
  // `bind` reads the `length` and the `name` of its target; the native
  // built-ins do not. An accessor there would run where it must not, thus the
  // wrapper refuses such a function. A Proxy cannot be seen from here.
  function accessor(fn, key, inherited) {
    for (var o = fn; o !== null; o = inherited ? _protoOf(o) : null) {
      var d = _descriptor(o, key);
      if (d !== undefined) return !_hasOwn(d, "value");
    }
    return false;
  }
  function bound(fn, all) {
    if (typeof fn === "function" && (accessor(fn, "length", false) || accessor(fn, "name", true))) {
      throw new _TypeError("post script: a function with a getter for its name or length cannot be started here");
    }
    return _bindAll(fn, all);
  }
  // The `this` and the items of the array-like `list`, for `bind`.
  function withList(thisArg, list) {
    var all = [thisArg];
    if (list === null || list === undefined) return all;
    if (!isObject(list)) throw new _TypeError("the argument list is not an object");
    var len = toLen(list.length);
    if (len > _maxArgs) {
      throw new _RangeError("post script argument list limit exceeded: max " + _maxArgs + " items");
    }
    for (var i = 0; i < len; i++) all[i + 1] = list[i];
    return all;
  }
  def(Function.prototype, "call", function (thisArg) {
    var all = [thisArg];
    for (var i = 1; i < arguments.length; i++) all[i] = arguments[i];
    return bound(this, all)();
  });
  def(Function.prototype, "apply", function (thisArg, list) {
    if (typeof this !== "function") throw new _TypeError("apply needs a function");
    return bound(this, withList(thisArg, list))();
  });
  def(Reflect, "apply", function (target, thisArg, list) {
    if (typeof target !== "function") throw new _TypeError("Reflect.apply needs a function");
    if (!isObject(list)) throw new _TypeError("the argument list is not an object");
    return bound(target, withList(thisArg, list))();
  });
  function eachOf(values, next, isMap) {
    // One declared parameter, as the native `forEach` has.
    return function (fn) {
      var thisArg = arguments[1];
      var it = values(this);
      if (typeof fn !== "function") throw new _TypeError("forEach callback is not a function");
      var f = thisArg === undefined ? fn : bound(fn, [thisArg]);
      for (var r = next(it); !r.done; r = next(it)) {
        if (isMap) f(r.value[1], r.value[0], this); else f(r.value, r.value, this);
      }
    };
  }
  def(Map.prototype, "forEach", eachOf(_mapEntries, _mapNext, true));
  def(Set.prototype, "forEach", eachOf(_setValues, _setNext, false));
  // InternalizeJSONProperty of ECMA-262.
  function revive(holder, key, reviver) {
    var val = holder[key];
    if (isObject(val)) {
      var names = null, len;
      if (_isArray(val)) len = toLen(val.length);
      else { names = _keys(val); len = names.length; }
      for (var i = 0; i < len; i++) {
        var name = names === null ? _String(i) : names[i];
        var next = revive(val, name, reviver);
        if (next === undefined) _delete(val, name);
        else _define(val, name, { value: next, writable: true, enumerable: true, configurable: true });
      }
    }
    return bound(reviver, [holder, key, val])();
  }
  def(JSON, "parse", function (text, reviver) {
    var value = _parse(text);
    if (typeof reviver !== "function") return value;
    return revive({ "": value }, "", reviver);
  });
})();
"#;

#[cfg(test)]
#[path = "js_callbacks_call_tests.rs"]
mod tests;
