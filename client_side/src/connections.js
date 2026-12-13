const net = require("net");
const readline = require("readline");

const client = net.createConnection({ host: "127.0.0.1", port: 5124 }, () => {
  console.log("connected to 127.0.0.1:5124");

  const input = readline.createInterface({
    input: process.stdin,
    output: process.stdout,
    prompt: "> ",
  });

  input.prompt();
  input.on("line", (line) => {
    client.write(line + "\n");
    input.prompt();
  });
});

client.on("data", (data) => {
  console.log(data.toString());
});

client.on("error", (error) => {
  console.error(error.message);
});
