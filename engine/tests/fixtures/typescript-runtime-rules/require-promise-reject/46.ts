new Promise((resolve)=>{ fs.readFile('x',(err)=>{ try{}catch(err){ var err = 1; } resolve(); }); });
