// Benchmark "c1908" written by ABC on Thu Sep 25 10:00:14 2025

module c1908 ( 
    G101, G104, G107, G110, G113, G116, G119, G122, G125, G128, G131, G134,
    G137, G140, G143, G146, G210, G214, G217, G221, G224, G227, G234, G237,
    G469, G472, G475, G478, G898, G900, G902, G952, G953,
    G3, G6, G9, G12, G30, G45, G48, G15, G18, G21, G24, G27, G33, G36, G39,
    G42, G75, G51, G54, G60, G63, G66, G69, G72, G57  );
  input  G101, G104, G107, G110, G113, G116, G119, G122, G125, G128,
    G131, G134, G137, G140, G143, G146, G210, G214, G217, G221, G224, G227,
    G234, G237, G469, G472, G475, G478, G898, G900, G902, G952, G953;
  output G3, G6, G9, G12, G30, G45, G48, G15, G18, G21, G24, G27, G33, G36,
    G39, G42, G75, G51, G54, G60, G63, G66, G69, G72, G57;
  wire new_n59, new_n60, new_n61, new_n62, new_n63, new_n64, new_n65,
    new_n66, new_n67, new_n68, new_n69, new_n70, new_n71, new_n72, new_n73,
    new_n74, new_n75, new_n76, new_n77, new_n78, new_n79, new_n80, new_n81,
    new_n82, new_n83, new_n84, new_n85, new_n86, new_n87, new_n88, new_n89,
    new_n90, new_n91, new_n92, new_n93, new_n94, new_n95, new_n96, new_n97,
    new_n98, new_n99, new_n100, new_n101, new_n102, new_n103, new_n104,
    new_n105, new_n106, new_n107, new_n108, new_n109, new_n110, new_n111,
    new_n112, new_n113, new_n114, new_n115, new_n116, new_n117, new_n118,
    new_n119, new_n120, new_n121, new_n122, new_n123, new_n124, new_n125,
    new_n126, new_n127, new_n128, new_n129, new_n130, new_n131, new_n132,
    new_n133, new_n134, new_n135, new_n136, new_n137, new_n138, new_n139,
    new_n140, new_n141, new_n142, new_n143, new_n144, new_n145, new_n146,
    new_n147, new_n148, new_n149, new_n150, new_n151, new_n152, new_n153,
    new_n154, new_n155, new_n156, new_n157, new_n158, new_n159, new_n160,
    new_n161, new_n162, new_n163, new_n164, new_n165, new_n166, new_n167,
    new_n168, new_n169, new_n170, new_n172, new_n173, new_n174, new_n175,
    new_n176, new_n178, new_n179, new_n181, new_n182, new_n183, new_n185,
    new_n186, new_n187, new_n188, new_n189, new_n190, new_n191, new_n193,
    new_n194, new_n195, new_n197, new_n198, new_n200, new_n201, new_n202,
    new_n203, new_n204, new_n206, new_n208, new_n210, new_n212, new_n213,
    new_n215, new_n216, new_n217, new_n218, new_n219, new_n221, new_n223,
    new_n225, new_n227, new_n228, new_n229, new_n230, new_n231, new_n232,
    new_n233, new_n234, new_n235, new_n236, new_n237, new_n238, new_n239,
    new_n240, new_n241, new_n242, new_n243, new_n244, new_n245, new_n246,
    new_n248, new_n249, new_n250, new_n252, new_n253, new_n255, new_n256,
    new_n258, new_n259, new_n261, new_n262, new_n264, new_n265, new_n267,
    new_n268, new_n270, new_n271;
  INV_X1    g000(.A(G101), .ZN(new_n59));
  INV_X1    g001(.A(G104), .ZN(new_n60));
  INV_X1    g002(.A(G107), .ZN(new_n61));
  INV_X1    g003(.A(G110), .ZN(new_n62));
  INV_X1    g004(.A(G116), .ZN(new_n63));
  INV_X1    g005(.A(G119), .ZN(new_n64));
  INV_X1    g006(.A(G122), .ZN(new_n65));
  INV_X1    g007(.A(G125), .ZN(new_n66));
  INV_X1    g008(.A(G128), .ZN(new_n67));
  INV_X1    g009(.A(G131), .ZN(new_n68));
  INV_X1    g010(.A(G134), .ZN(new_n69));
  INV_X1    g011(.A(G137), .ZN(new_n70));
  INV_X1    g012(.A(G140), .ZN(new_n71));
  INV_X1    g013(.A(G143), .ZN(new_n72));
  INV_X1    g014(.A(G146), .ZN(new_n73));
  INV_X1    g015(.A(G210), .ZN(new_n74));
  INV_X1    g016(.A(G217), .ZN(new_n75));
  INV_X1    g017(.A(G224), .ZN(new_n76));
  INV_X1    g018(.A(G234), .ZN(new_n77));
  INV_X1    g019(.A(G237), .ZN(new_n78));
  INV_X1    g020(.A(G902), .ZN(new_n79));
  INV_X1    g021(.A(G952), .ZN(new_n80));
  INV_X1    g022(.A(G953), .ZN(new_n81));
  OAI22_X1  g023(.A1(G119), .A2(new_n67), .B1(new_n64), .B2(G128), .ZN(new_n82));
  NAND3_X1  g024(.A1(G221), .A2(G234), .A3(new_n81), .ZN(new_n83));
  OAI22_X1  g025(.A1(new_n66), .A2(G140), .B1(G125), .B2(new_n71), .ZN(new_n84));
  INV_X1    g026(.A(new_n84), .ZN(new_n85));
  OAI22_X1  g027(.A1(new_n73), .A2(new_n85), .B1(G146), .B2(new_n84), .ZN(new_n86));
  XOR2_X1   g028(.A(new_n70), .B(new_n83), .Z(new_n87));
  XOR2_X1   g029(.A(new_n82), .B(new_n87), .Z(new_n88));
  XOR2_X1   g030(.A(G110), .B(new_n88), .Z(new_n89));
  XOR2_X1   g031(.A(new_n86), .B(new_n89), .Z(new_n90));
  INV_X1    g032(.A(new_n90), .ZN(new_n91));
  NOR2_X1   g033(.A1(G902), .A2(new_n90), .ZN(new_n92));
  OAI21_X1  g034(.A(G217), .B1(new_n77), .B2(G902), .ZN(new_n93));
  XOR2_X1   g035(.A(new_n92), .B(new_n93), .Z(new_n94));
  OAI22_X1  g036(.A1(G128), .A2(G143), .B1(new_n67), .B2(new_n72), .ZN(new_n95));
  INV_X1    g037(.A(new_n95), .ZN(new_n96));
  OAI22_X1  g038(.A1(new_n73), .A2(new_n96), .B1(G146), .B2(new_n95), .ZN(new_n97));
  INV_X1    g039(.A(new_n97), .ZN(new_n98));
  OAI22_X1  g040(.A1(G134), .A2(new_n70), .B1(new_n69), .B2(G137), .ZN(new_n99));
  OAI22_X1  g041(.A1(new_n68), .A2(new_n97), .B1(G131), .B2(new_n98), .ZN(new_n100));
  XOR2_X1   g042(.A(new_n99), .B(new_n100), .Z(new_n101));
  INV_X1    g043(.A(new_n101), .ZN(new_n102));
  OAI22_X1  g044(.A1(G116), .A2(new_n64), .B1(new_n63), .B2(G119), .ZN(new_n103));
  XOR2_X1   g045(.A(G113), .B(new_n103), .Z(new_n104));
  NOR3_X1   g046(.A1(new_n74), .A2(G953), .A3(G237), .ZN(new_n105));
  XNOR2_X1  g047(.A(new_n59), .B(new_n105), .ZN(new_n106));
  XOR2_X1   g048(.A(new_n104), .B(new_n106), .Z(new_n107));
  XOR2_X1   g049(.A(new_n102), .B(new_n107), .Z(new_n108));
  NOR2_X1   g050(.A1(G902), .A2(new_n108), .ZN(new_n109));
  XOR2_X1   g051(.A(G472), .B(new_n109), .Z(new_n110));
  INV_X1    g052(.A(new_n110), .ZN(new_n111));
  NAND2_X1  g053(.A1(new_n94), .A2(new_n110), .ZN(new_n112));
  OAI21_X1  g054(.A(G214), .B1(G237), .B2(G902), .ZN(new_n113));
  OAI21_X1  g055(.A(G210), .B1(G237), .B2(G902), .ZN(new_n114));
  OAI22_X1  g056(.A1(G104), .A2(new_n61), .B1(new_n60), .B2(G107), .ZN(new_n115));
  XOR2_X1   g057(.A(G101), .B(new_n115), .Z(new_n116));
  XOR2_X1   g058(.A(new_n104), .B(new_n116), .Z(new_n117));
  OAI22_X1  g059(.A1(G110), .A2(new_n65), .B1(new_n62), .B2(G122), .ZN(new_n118));
  XOR2_X1   g060(.A(new_n117), .B(new_n118), .Z(new_n119));
  INV_X1    g061(.A(new_n119), .ZN(new_n120));
  NOR2_X1   g062(.A1(new_n76), .A2(G953), .ZN(new_n121));
  OAI22_X1  g063(.A1(new_n66), .A2(new_n97), .B1(G125), .B2(new_n98), .ZN(new_n122));
  XOR2_X1   g064(.A(new_n121), .B(new_n122), .Z(new_n123));
  XOR2_X1   g065(.A(new_n119), .B(new_n123), .Z(new_n124));
  AND2_X1   g066(.A1(new_n79), .A2(new_n124), .ZN(new_n125));
  XOR2_X1   g067(.A(new_n114), .B(new_n125), .Z(new_n126));
  INV_X1    g068(.A(new_n126), .ZN(new_n127));
  NAND2_X1  g069(.A1(new_n113), .A2(new_n127), .ZN(new_n128));
  OAI21_X1  g070(.A(G221), .B1(new_n77), .B2(G902), .ZN(new_n129));
  INV_X1    g071(.A(new_n129), .ZN(new_n130));
  OAI22_X1  g072(.A1(new_n62), .A2(new_n71), .B1(G110), .B2(G140), .ZN(new_n131));
  NAND2_X1  g073(.A1(G227), .A2(new_n81), .ZN(new_n132));
  XOR2_X1   g074(.A(new_n131), .B(new_n132), .Z(new_n133));
  XOR2_X1   g075(.A(new_n116), .B(new_n133), .Z(new_n134));
  XOR2_X1   g076(.A(new_n102), .B(new_n134), .Z(new_n135));
  NOR2_X1   g077(.A1(G902), .A2(new_n135), .ZN(new_n136));
  XOR2_X1   g078(.A(G469), .B(new_n136), .Z(new_n137));
  NAND2_X1  g079(.A1(new_n129), .A2(new_n137), .ZN(new_n138));
  OR2_X1    g080(.A1(new_n128), .A2(new_n138), .ZN(new_n139));
  OR2_X1    g081(.A1(new_n112), .A2(new_n139), .ZN(new_n140));
  OAI22_X1  g082(.A1(G116), .A2(G122), .B1(new_n63), .B2(new_n65), .ZN(new_n141));
  OAI22_X1  g083(.A1(new_n61), .A2(G134), .B1(G107), .B2(new_n69), .ZN(new_n142));
  XOR2_X1   g084(.A(new_n141), .B(new_n142), .Z(new_n143));
  NOR3_X1   g085(.A1(new_n75), .A2(new_n77), .A3(G953), .ZN(new_n144));
  XOR2_X1   g086(.A(new_n143), .B(new_n144), .Z(new_n145));
  XOR2_X1   g087(.A(new_n96), .B(new_n145), .Z(new_n146));
  NOR2_X1   g088(.A1(G902), .A2(new_n146), .ZN(new_n147));
  XOR2_X1   g089(.A(G478), .B(new_n147), .Z(new_n148));
  INV_X1    g090(.A(new_n148), .ZN(new_n149));
  NAND3_X1  g091(.A1(G214), .A2(new_n78), .A3(new_n81), .ZN(new_n150));
  XOR2_X1   g092(.A(new_n86), .B(new_n150), .Z(new_n151));
  OAI22_X1  g093(.A1(new_n68), .A2(G143), .B1(G131), .B2(new_n72), .ZN(new_n152));
  XNOR2_X1  g094(.A(G104), .B(G113), .ZN(new_n153));
  XOR2_X1   g095(.A(G122), .B(new_n153), .Z(new_n154));
  XOR2_X1   g096(.A(new_n151), .B(new_n154), .Z(new_n155));
  XOR2_X1   g097(.A(new_n152), .B(new_n155), .Z(new_n156));
  NOR2_X1   g098(.A1(G902), .A2(new_n156), .ZN(new_n157));
  XOR2_X1   g099(.A(G475), .B(new_n157), .Z(new_n158));
  INV_X1    g100(.A(new_n158), .ZN(new_n159));
  NOR2_X1   g101(.A1(new_n148), .A2(new_n158), .ZN(new_n160));
  INV_X1    g102(.A(new_n160), .ZN(new_n161));
  OR2_X1    g103(.A1(G898), .A2(new_n81), .ZN(new_n162));
  NOR2_X1   g104(.A1(new_n77), .A2(new_n78), .ZN(new_n163));
  INV_X1    g105(.A(new_n163), .ZN(new_n164));
  NAND2_X1  g106(.A1(G902), .A2(new_n164), .ZN(new_n165));
  NAND3_X1  g107(.A1(G952), .A2(new_n164), .A3(new_n81), .ZN(new_n166));
  OAI21_X1  g108(.A(new_n166), .B1(new_n162), .B2(new_n165), .ZN(new_n167));
  INV_X1    g109(.A(new_n167), .ZN(new_n168));
  NAND2_X1  g110(.A1(new_n160), .A2(new_n167), .ZN(new_n169));
  NOR2_X1   g111(.A1(new_n140), .A2(new_n169), .ZN(new_n170));
  XNOR2_X1  g112(.A(new_n59), .B(new_n170), .ZN(G3));
  NAND2_X1  g113(.A1(new_n94), .A2(new_n111), .ZN(new_n172));
  INV_X1    g114(.A(new_n172), .ZN(new_n173));
  OR2_X1    g115(.A1(new_n139), .A2(new_n172), .ZN(new_n174));
  NAND3_X1  g116(.A1(new_n149), .A2(new_n158), .A3(new_n167), .ZN(new_n175));
  NOR2_X1   g117(.A1(new_n174), .A2(new_n175), .ZN(new_n176));
  XNOR2_X1  g118(.A(new_n60), .B(new_n176), .ZN(G6));
  NAND3_X1  g119(.A1(new_n148), .A2(new_n159), .A3(new_n167), .ZN(new_n178));
  NOR2_X1   g120(.A1(new_n174), .A2(new_n178), .ZN(new_n179));
  XNOR2_X1  g121(.A(new_n61), .B(new_n179), .ZN(G9));
  OR2_X1    g122(.A1(new_n94), .A2(new_n110), .ZN(new_n181));
  NOR2_X1   g123(.A1(new_n161), .A2(new_n181), .ZN(new_n182));
  NOR4_X1   g124(.A1(new_n161), .A2(new_n181), .A3(new_n168), .A4(new_n139), .ZN(new_n183));
  XNOR2_X1  g125(.A(new_n62), .B(new_n183), .ZN(G12));
  OR2_X1    g126(.A1(new_n94), .A2(new_n111), .ZN(new_n185));
  OR2_X1    g127(.A1(new_n139), .A2(new_n185), .ZN(new_n186));
  OR2_X1    g128(.A1(G900), .A2(new_n81), .ZN(new_n187));
  OAI21_X1  g129(.A(new_n166), .B1(new_n165), .B2(new_n187), .ZN(new_n188));
  INV_X1    g130(.A(new_n188), .ZN(new_n189));
  NAND3_X1  g131(.A1(new_n148), .A2(new_n159), .A3(new_n188), .ZN(new_n190));
  NOR2_X1   g132(.A1(new_n186), .A2(new_n190), .ZN(new_n191));
  XNOR2_X1  g133(.A(new_n67), .B(new_n191), .ZN(G30));
  NOR2_X1   g134(.A1(new_n149), .A2(new_n159), .ZN(new_n193));
  INV_X1    g135(.A(new_n193), .ZN(new_n194));
  NOR3_X1   g136(.A1(new_n189), .A2(new_n194), .A3(new_n140), .ZN(new_n195));
  XOR2_X1   g137(.A(G143), .B(new_n195), .Z(G45));
  NAND3_X1  g138(.A1(new_n149), .A2(new_n158), .A3(new_n188), .ZN(new_n197));
  NOR2_X1   g139(.A1(new_n186), .A2(new_n197), .ZN(new_n198));
  XNOR2_X1  g140(.A(new_n73), .B(new_n198), .ZN(G48));
  OR2_X1    g141(.A1(new_n130), .A2(new_n137), .ZN(new_n200));
  NOR2_X1   g142(.A1(new_n128), .A2(new_n200), .ZN(new_n201));
  INV_X1    g143(.A(new_n201), .ZN(new_n202));
  NAND3_X1  g144(.A1(new_n94), .A2(new_n110), .A3(new_n201), .ZN(new_n203));
  NOR2_X1   g145(.A1(new_n175), .A2(new_n203), .ZN(new_n204));
  XOR2_X1   g146(.A(G113), .B(new_n204), .Z(G15));
  NOR2_X1   g147(.A1(new_n178), .A2(new_n203), .ZN(new_n206));
  XOR2_X1   g148(.A(G116), .B(new_n206), .Z(G18));
  NOR3_X1   g149(.A1(new_n169), .A2(new_n202), .A3(new_n185), .ZN(new_n208));
  XOR2_X1   g150(.A(G119), .B(new_n208), .Z(G21));
  NOR4_X1   g151(.A1(new_n168), .A2(new_n172), .A3(new_n194), .A4(new_n202), .ZN(new_n210));
  XOR2_X1   g152(.A(G122), .B(new_n210), .Z(G24));
  OR2_X1    g153(.A1(new_n181), .A2(new_n197), .ZN(new_n212));
  NOR2_X1   g154(.A1(new_n202), .A2(new_n212), .ZN(new_n213));
  XNOR2_X1  g155(.A(new_n66), .B(new_n213), .ZN(G27));
  NAND2_X1  g156(.A1(new_n113), .A2(new_n126), .ZN(new_n215));
  NOR2_X1   g157(.A1(new_n138), .A2(new_n215), .ZN(new_n216));
  INV_X1    g158(.A(new_n216), .ZN(new_n217));
  NAND3_X1  g159(.A1(new_n94), .A2(new_n110), .A3(new_n216), .ZN(new_n218));
  NOR2_X1   g160(.A1(new_n197), .A2(new_n218), .ZN(new_n219));
  XOR2_X1   g161(.A(G131), .B(new_n219), .Z(G33));
  NOR2_X1   g162(.A1(new_n190), .A2(new_n218), .ZN(new_n221));
  XOR2_X1   g163(.A(G134), .B(new_n221), .Z(G36));
  NOR4_X1   g164(.A1(new_n161), .A2(new_n189), .A3(new_n185), .A4(new_n217), .ZN(new_n223));
  XNOR2_X1  g165(.A(new_n70), .B(new_n223), .ZN(G39));
  NOR2_X1   g166(.A1(new_n212), .A2(new_n217), .ZN(new_n225));
  XOR2_X1   g167(.A(G140), .B(new_n225), .Z(G42));
  NOR4_X1   g168(.A1(new_n204), .A2(new_n206), .A3(new_n208), .A4(new_n210), .ZN(new_n227));
  NOR4_X1   g169(.A1(new_n176), .A2(new_n179), .A3(new_n170), .A4(new_n183), .ZN(new_n228));
  NAND2_X1  g170(.A1(new_n227), .A2(new_n228), .ZN(new_n229));
  OR2_X1    g171(.A1(new_n191), .A2(new_n195), .ZN(new_n230));
  OR4_X1    g172(.A1(new_n223), .A2(new_n225), .A3(new_n219), .A4(new_n221), .ZN(new_n231));
  NOR4_X1   g173(.A1(new_n198), .A2(new_n213), .A3(new_n230), .A4(new_n231), .ZN(new_n232));
  NAND3_X1  g174(.A1(new_n227), .A2(new_n228), .A3(new_n232), .ZN(new_n233));
  INV_X1    g175(.A(new_n233), .ZN(new_n234));
  NOR2_X1   g176(.A1(new_n200), .A2(new_n215), .ZN(new_n235));
  INV_X1    g177(.A(new_n235), .ZN(new_n236));
  NOR3_X1   g178(.A1(new_n160), .A2(new_n172), .A3(new_n193), .ZN(new_n237));
  OAI21_X1  g179(.A(new_n235), .B1(new_n182), .B2(new_n237), .ZN(new_n238));
  NAND2_X1  g180(.A1(new_n160), .A2(new_n173), .ZN(new_n239));
  XOR2_X1   g181(.A(new_n113), .B(new_n130), .Z(new_n240));
  OR4_X1    g182(.A1(new_n137), .A2(new_n240), .A3(new_n239), .A4(new_n127), .ZN(new_n241));
  AOI21_X1  g183(.A(new_n163), .B1(new_n238), .B2(new_n241), .ZN(new_n242));
  OAI21_X1  g184(.A(new_n173), .B1(new_n201), .B2(new_n216), .ZN(new_n243));
  OAI21_X1  g185(.A(new_n243), .B1(new_n112), .B2(new_n236), .ZN(new_n244));
  NOR2_X1   g186(.A1(new_n161), .A2(new_n166), .ZN(new_n245));
  AOI211_X1 g187(.A(new_n242), .B(new_n233), .C1(new_n244), .C2(new_n245), .ZN(new_n246));
  OAI221_X1 g188(.A(new_n81), .B1(new_n80), .B2(new_n246), .C1(new_n236), .C2(new_n239), .ZN(G75));
  NOR3_X1   g189(.A1(new_n74), .A2(new_n79), .A3(new_n234), .ZN(new_n248));
  NOR2_X1   g190(.A1(new_n124), .A2(new_n248), .ZN(new_n249));
  NOR2_X1   g191(.A1(G952), .A2(new_n81), .ZN(new_n250));
  AOI211_X1 g192(.A(new_n250), .B(new_n249), .C1(new_n124), .C2(new_n248), .ZN(G51));
  NAND3_X1  g193(.A1(G469), .A2(G902), .A3(new_n233), .ZN(new_n252));
  NOR2_X1   g194(.A1(new_n135), .A2(new_n252), .ZN(new_n253));
  AOI211_X1 g195(.A(new_n253), .B(new_n250), .C1(new_n135), .C2(new_n252), .ZN(G54));
  NAND3_X1  g196(.A1(G475), .A2(G902), .A3(new_n233), .ZN(new_n255));
  NOR2_X1   g197(.A1(new_n156), .A2(new_n255), .ZN(new_n256));
  AOI211_X1 g198(.A(new_n250), .B(new_n256), .C1(new_n156), .C2(new_n255), .ZN(G60));
  NAND3_X1  g199(.A1(G478), .A2(G902), .A3(new_n233), .ZN(new_n258));
  NOR2_X1   g200(.A1(new_n146), .A2(new_n258), .ZN(new_n259));
  AOI211_X1 g201(.A(new_n250), .B(new_n259), .C1(new_n146), .C2(new_n258), .ZN(G63));
  NOR3_X1   g202(.A1(new_n75), .A2(new_n79), .A3(new_n234), .ZN(new_n261));
  NOR2_X1   g203(.A1(new_n91), .A2(new_n261), .ZN(new_n262));
  AOI211_X1 g204(.A(new_n250), .B(new_n262), .C1(new_n91), .C2(new_n261), .ZN(G66));
  OAI22_X1  g205(.A1(new_n76), .A2(new_n81), .B1(G953), .B2(new_n229), .ZN(new_n264));
  INV_X1    g206(.A(new_n264), .ZN(new_n265));
  OAI221_X1 g207(.A(new_n162), .B1(new_n119), .B2(new_n265), .C1(new_n120), .C2(new_n264), .ZN(G69));
  OAI221_X1 g208(.A(new_n187), .B1(new_n84), .B2(new_n102), .C1(new_n85), .C2(new_n101), .ZN(new_n267));
  OAI221_X1 g209(.A(new_n187), .B1(G227), .B2(new_n81), .C1(G953), .C2(new_n232), .ZN(new_n268));
  XNOR2_X1  g210(.A(new_n267), .B(new_n268), .ZN(G72));
  NAND3_X1  g211(.A1(G472), .A2(G902), .A3(new_n233), .ZN(new_n270));
  NOR2_X1   g212(.A1(new_n108), .A2(new_n270), .ZN(new_n271));
  AOI211_X1 g213(.A(new_n271), .B(new_n250), .C1(new_n108), .C2(new_n270), .ZN(G57));
endmodule


