## #8430 - More callback paths count their steps

**Decided.** `js_callbacks_call.rs` replaces `Function.prototype.call` and
`apply`, `Reflect.apply`, and `JSON.parse` with a
reviver. Each one calls a bound function from script code, which Boa counts.

**What changes for a post.** Each wrapper is one more script call for each
level (recursion limit 64). An argument list of more than 100,000 items is
refused. So is a function with a getter for its `name` or `length`: `bind`
reads both, and the native built-ins do not. A Proxy of a function sees these
reads.

**`Map` and `Set` `forEach` stay native** (audit 8297459894). Boa locks a
`Map` or a `Set` while an iterator of it lives, and releases the lock when the
collector takes the iterator. The collector can run while the `Map` or `Set`
is borrowed, and Boa then panics. A wrapper that walks one in script code needs
an iterator. Dropped: a copy of the entries first, which does not see a change
during the walk as the native method does. Their callbacks are not counted.

**Still not counted.** The callbacks of typed arrays, `Object.groupBy` and
`Map.groupBy`, `String.prototype.replace` and `replaceAll` with a function,
`JSON.stringify` replacers, and what native code starts by itself: `toString`,
`valueOf`, getters, Proxy traps and iterators. There only the loop limit of
each call applies. The issue stays open for these.

**Dropped.** A fixed number of arguments for `apply`: `Math.max.apply(null,
list)` is a usual form in posts.

**Cost to change later.** Small: one file, and the two go away if Boa counts
nested runs.
