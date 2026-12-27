// React's components.
const assign = Object.assign, emptyObject = {};
function Component(props, context, updater) { this.props = props; this.context = context; this.refs = emptyObject; this.updater = updater || { enqueueSetState(i, s) { i.state = s } } }
Component.prototype.isReactComponent = {};
Component.prototype.setState = function (partial, callback) { if (typeof partial !== 'object') throw Error('takes an object'); this.updater.enqueueSetState(this, partial, callback, 'setState') };
Component.prototype.forceUpdate = function (callback) { return 'forced' };
function ComponentDummy() { }
ComponentDummy.prototype = Component.prototype;
function PureComponent(props, context, updater) { this.props = props; this.context = context; this.refs = emptyObject; this.updater = updater || { enqueueSetState(i, s) { i.state = { pure: s } } } }
const pureComponentPrototype = PureComponent.prototype = new ComponentDummy;
pureComponentPrototype.constructor = PureComponent;
assign(pureComponentPrototype, Component.prototype);
pureComponentPrototype.isPureReactComponent = true;
const a = new Component({ a: 1 }), b = new PureComponent({ b: 1 });
a.setState({ s: 1 }); b.setState({ s: 2 });
console.log(a.state, b.state, a.forceUpdate(), b.forceUpdate(), a.isPureReactComponent, b.isPureReactComponent);
console.log(b instanceof PureComponent, b instanceof Component, a instanceof PureComponent, b.constructor === PureComponent);
function isClass(type) { return !!(type.prototype && type.prototype.isReactComponent) }
const Fun = (p) => p.x; function Plain(p) { return p.y } async function As() { }
console.log([Component, PureComponent, Fun, Plain, As, ComponentDummy].map(isClass).join());
console.log(Object.keys(pureComponentPrototype).join(), Object.keys(Component.prototype).join());
try { a.setState(5) } catch (e) { console.log(e.message) }
console.log(b);
