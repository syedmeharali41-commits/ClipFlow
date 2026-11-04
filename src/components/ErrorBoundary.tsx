import { Component } from 'react';
import type { ErrorInfo, ReactNode } from 'react';
export class ErrorBoundary extends Component<{ children: ReactNode }, { error: string | null }> {
  state = { error: null as string | null };
  static getDerivedStateFromError(error: Error) {
    return { error: error.message };
  }
  componentDidCatch(error: Error, info: ErrorInfo) {
    console.error('ClipFlow interface error', error, info.componentStack);
  }
  render() {
    return this.state.error ? (
      <main className="error-boundary">
        <h1>ClipFlow couldn’t display this view.</h1>
        <p>{this.state.error}</p>
        <button className="button primary" onClick={() => location.reload()}>
          Reload ClipFlow
        </button>
      </main>
    ) : (
      this.props.children
    );
  }
}
