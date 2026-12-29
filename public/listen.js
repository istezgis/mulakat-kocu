// Mikrofondan gelen örnekleri sayfaya geçirir. Ayrı dosyadır, çünkü tarayıcı bunu ayrı bir iş
// parçacığında çalıştırır; ekran meşgulken bile ses parçası kaybolmaz.
registerProcessor(
  "listen",
  class extends AudioWorkletProcessor {
    process([input]) {
      if (input[0]) this.port.postMessage(input[0].slice());
      return true;
    }
  },
);
