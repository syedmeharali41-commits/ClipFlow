import React from 'react';
import { CheckCircle2, AlertCircle } from 'lucide-react';

interface ToastProps {
  message: string | null;
  type?: 'success' | 'error';
}

export const Toast: React.FC<ToastProps> = ({ message, type = 'success' }) => {
  if (!message) return null;

  return (
    <div className={`toast toast-${type}`}>
      {type === 'success' ? <CheckCircle2 size={13} /> : <AlertCircle size={13} />}
      <span>{message}</span>
    </div>
  );
};
