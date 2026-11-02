import React, { useRef, useEffect } from 'react';
import { Search, X } from 'lucide-react';

interface SearchBarProps {
  value: string;
  onChange: (val: string) => void;
  onClear: () => void;
}

export const SearchBar: React.FC<SearchBarProps> = ({ value, onChange, onClear }) => {
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  return (
    <div className="search-container">
      <Search className="search-icon" size={12} />
      <input
        ref={inputRef}
        type="text"
        className="search-input"
        placeholder="Search history... (1-9 to paste)"
        value={value}
        onChange={(e) => onChange(e.target.value)}
      />
      {value && (
        <button className="clear-search" onClick={onClear} title="Clear search">
          <X size={11} />
        </button>
      )}
    </div>
  );
};
