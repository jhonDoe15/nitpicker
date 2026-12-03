import {useState, useEffect} from "react";
function C(){
const [v,setV]=useState(0);
useEffect(()=>{
try {} catch(f) { var f = () => { setV(v+1); }; f(); }
},[v]);
}
