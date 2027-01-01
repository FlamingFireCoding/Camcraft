## #8430 - More callback paths count their steps

**Decided.** `js_callbacks_call.rs` replaces `Function.prototype.call` and
`apply`, `Reflect.apply`, `Map` and `Set` `forEach`, and `JSON.parse` with a
reviver. Each one calls a bound function from script code, which Boa counts.

**What changes for a post.** Each wrapper is one more script call for each
level (recursion limit 64). An argument list of more than 100,000 items is
refused. So is a function with a getter for its `name` or `length`: `bind`
reads both, and the native built-ins do not. A Proxy of a function sees these
reads.

**Second step.** `js_callbacks_more.rs` replaces the callbacks of typed
arrays, `Object.groupBy`, `Map.groupBy`, `replace` and `replaceAll` with a
function, and `JSON.stringify` with a replacer function. A typed array with its
own constructor, and a RegExp with its own `exec`, are refused by name.

**Still not counted.** What native code starts by itself: `toString`,
`valueOf`, getters, Proxy traps and iterators, and `RegExp`'s own
`Symbol.replace` called by hand. There only the loop limit of each call
applies. A wrapper cannot reach these, thus the issue stays open for them.

**Dropped.** A fixed number of arguments for `apply`: `Math.max.apply(null,
list)` is a usual form in posts.

**Cost to change later.** Small: one file, and the two go away if Boa counts
nested runs.
