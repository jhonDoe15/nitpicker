import React, { Component, PureComponent } from 'react';
export class Plain extends Component {
  render() { return null; }
}
export class Boundary extends React.Component {
  static getDerivedStateFromError() { return {}; }
  render() { return null; }
}
export class Catcher extends PureComponent {
  componentDidCatch() {}
  render() { return null; }
}
export class NotStatic extends Component {
  getDerivedStateFromError() {}
}
export default class extends React.PureComponent {}
const Expression = class extends Component {};
register(class extends Component {});
declare function register(value: unknown): void;
@sealed
class Decorated extends Component {}
declare function sealed(value: unknown): void;
class Other extends Base {}
declare class Base {}
export { Expression, Decorated, Other };
