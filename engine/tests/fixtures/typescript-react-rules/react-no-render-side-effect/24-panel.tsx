import { useEffect, useState } from 'react';
import { useHistory, useNavigate } from 'react-router-dom';
import { useRouter } from 'next/navigation';
export function Panel({ user, title, navigate: go, past }) {
  const navigate = useNavigate();
  const router = useRouter();
  document.addEventListener('keydown', onKey);
  return <div>{title}</div>;
}