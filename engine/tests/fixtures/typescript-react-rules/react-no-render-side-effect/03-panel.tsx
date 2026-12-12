import { useEffect, useState } from 'react';
import { useHistory, useNavigate } from 'react-router-dom';
import { useRouter } from 'next/navigation';
export function Panel({ user, title, navigate: go, past }) {
  const navigate = useNavigate();
  const router = useRouter();
  useEffect(() => { document.title = title; document.addEventListener('click', close); return () => { document.removeEventListener('click', close); }; }, [title]);
  return <div>{title}</div>;
}