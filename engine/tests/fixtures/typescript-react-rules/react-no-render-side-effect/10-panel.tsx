import { useEffect, useState } from 'react';
import { useHistory, useNavigate } from 'react-router-dom';
import { useRouter } from 'next/navigation';
export function Panel({ user, title, navigate: go, past }) {
  const navigate = useNavigate();
  const router = useRouter();
  const document = useFrame(); document.addEventListener('click', onClick); document.title = title;
  return <div>{title}</div>;
}