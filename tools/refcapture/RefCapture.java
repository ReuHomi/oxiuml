package com.easyuml.app;

import java.nio.file.*;
import java.nio.charset.StandardCharsets;
import javax.swing.*;
import com.baselet.control.config.Config;
import com.baselet.control.enums.Program;
import com.baselet.control.enums.RuntimeType;
import com.baselet.diagram.DiagramHandler;
import com.baselet.diagram.io.DiagramFileHandler;
import com.easyuml.parser.NodeMermaidParser;
import com.easyuml.parser.model.ParseResult;

public class RefCapture {
 public static void main(String[] args) throws Exception {
  Program.init("15.2.0-SNAPSHOT", RuntimeType.BATCH);
  if (Config.getInstance().getUiManager() == null) Config.getInstance().setUiManager(UIManager.getSystemLookAndFeelClassName());
  Path out=Paths.get(args[0]); Files.createDirectories(out);
  try (NodeMermaidParser parser=NodeMermaidParser.fromRepository()) {
   for (int i=1;i<args.length;i++) {
    Path input=Paths.get(args[i]); String name=input.getFileName().toString().replaceFirst("\\.mmd$", "");
    try {
     ParseResult result=parser.parse(Files.readString(input, StandardCharsets.UTF_8));
     if (!result.isOk()) { System.err.println("FAIL "+name+" "+result.getErrors()); continue; }
     SwingUtilities.invokeAndWait(() -> {
      try {
       DiagramHandler handler=DiagramHandler.forExport(null);
       new DiagramApplier(handler).apply(result);
       ImageExport.write(handler, ImageExport.PNG, out.resolve(name+".png").toFile());
       Path uxf=out.resolve(name+".uxf"); Files.write(uxf, new byte[0]);
       DiagramFileHandler.createInstance(handler, uxf.toFile()).doSave();
       System.out.println("OK "+name+" elements="+handler.getDrawPanel().getGridElements().size());
      } catch(Exception e) { throw new RuntimeException(e); }
     });
    } catch(Exception e) { System.err.println("FAIL "+name); e.printStackTrace(); }
   }
  }
  System.exit(0);
 }
}
