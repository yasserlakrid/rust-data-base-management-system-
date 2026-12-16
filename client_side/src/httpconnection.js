
async function connect(){
  
    const response = await fetch("http://127.0.0.1:5125" , {
  method: "POST",
  headers: { 'Content-Type': 'text/plain; charset=utf-8' },
})
    let data = await response.text();
    console.log(data);
}


async function read(){
  
    const response = await fetch("http://127.0.0.1:5125" , {
  method: "POST",
  headers: { 'Content-Type': 'text/plain; charset=utf-8' },
  body:"s 1 1"
})
    let data = await response.text();
    console.log(data);
}
await connect();
