// Benchmark "c1355" written by ABC on Thu Sep 25 10:00:13 2025

module c1355 ( 
    G1gat, G8gat, G15gat, G22gat, G29gat, G36gat, G43gat, G50gat, G57gat,
    G64gat, G71gat, G78gat, G85gat, G92gat, G99gat, G106gat, G113gat,
    G120gat, G127gat, G134gat, G141gat, G148gat, G155gat, G162gat, G169gat,
    G176gat, G183gat, G190gat, G197gat, G204gat, G211gat, G218gat, G225gat,
    G226gat, G227gat, G228gat, G229gat, G230gat, G231gat, G232gat, G233gat,
    G1324gat, G1325gat, G1326gat, G1327gat, G1328gat, G1329gat, G1330gat,
    G1331gat, G1332gat, G1333gat, G1334gat, G1335gat, G1336gat, G1337gat,
    G1338gat, G1339gat, G1340gat, G1341gat, G1342gat, G1343gat, G1344gat,
    G1345gat, G1346gat, G1347gat, G1348gat, G1349gat, G1350gat, G1351gat,
    G1352gat, G1353gat, G1354gat, G1355gat  );
  input  G1gat, G8gat, G15gat, G22gat, G29gat, G36gat, G43gat, G50gat,
    G57gat, G64gat, G71gat, G78gat, G85gat, G92gat, G99gat, G106gat,
    G113gat, G120gat, G127gat, G134gat, G141gat, G148gat, G155gat, G162gat,
    G169gat, G176gat, G183gat, G190gat, G197gat, G204gat, G211gat, G218gat,
    G225gat, G226gat, G227gat, G228gat, G229gat, G230gat, G231gat, G232gat,
    G233gat;
  output G1324gat, G1325gat, G1326gat, G1327gat, G1328gat, G1329gat, G1330gat,
    G1331gat, G1332gat, G1333gat, G1334gat, G1335gat, G1336gat, G1337gat,
    G1338gat, G1339gat, G1340gat, G1341gat, G1342gat, G1343gat, G1344gat,
    G1345gat, G1346gat, G1347gat, G1348gat, G1349gat, G1350gat, G1351gat,
    G1352gat, G1353gat, G1354gat, G1355gat;
  wire new_n74, new_n75, new_n76, new_n77, new_n78, new_n79, new_n80,
    new_n81, new_n82, new_n83, new_n84, new_n85, new_n86, new_n87, new_n88,
    new_n89, new_n90, new_n91, new_n92, new_n93, new_n94, new_n95, new_n96,
    new_n97, new_n98, new_n99, new_n100, new_n101, new_n102, new_n103,
    new_n104, new_n105, new_n106, new_n107, new_n108, new_n109, new_n110,
    new_n111, new_n112, new_n113, new_n114, new_n115, new_n116, new_n117,
    new_n118, new_n119, new_n120, new_n121, new_n122, new_n123, new_n124,
    new_n125, new_n126, new_n127, new_n128, new_n129, new_n130, new_n131,
    new_n132, new_n133, new_n134, new_n135, new_n136, new_n137, new_n138,
    new_n139, new_n140, new_n141, new_n142, new_n143, new_n144, new_n145,
    new_n146, new_n147, new_n148, new_n149, new_n150, new_n151, new_n152,
    new_n153, new_n154, new_n155, new_n156, new_n157, new_n158, new_n159,
    new_n160, new_n161, new_n162, new_n163, new_n164, new_n165, new_n166,
    new_n167, new_n168, new_n169, new_n170, new_n171, new_n172, new_n173,
    new_n174, new_n175, new_n176, new_n177, new_n178, new_n179, new_n180,
    new_n181, new_n182, new_n183, new_n184, new_n185, new_n186, new_n187,
    new_n188, new_n189, new_n190, new_n191, new_n192, new_n193, new_n194,
    new_n195, new_n196, new_n197, new_n198, new_n199, new_n200, new_n201,
    new_n202, new_n203, new_n204, new_n205, new_n206, new_n208, new_n210,
    new_n212, new_n214, new_n215, new_n216, new_n218, new_n220, new_n222,
    new_n224, new_n225, new_n226, new_n228, new_n230, new_n232, new_n234,
    new_n235, new_n237, new_n239, new_n241, new_n243, new_n244, new_n245,
    new_n246, new_n247, new_n249, new_n251, new_n253, new_n255, new_n256,
    new_n258, new_n260, new_n262, new_n264, new_n265, new_n267, new_n269,
    new_n271, new_n273, new_n274, new_n276, new_n278, new_n280;
  INV_X1    g000(.A(G1gat), .ZN(new_n74));
  INV_X1    g001(.A(G8gat), .ZN(new_n75));
  INV_X1    g002(.A(G15gat), .ZN(new_n76));
  INV_X1    g003(.A(G22gat), .ZN(new_n77));
  INV_X1    g004(.A(G29gat), .ZN(new_n78));
  INV_X1    g005(.A(G36gat), .ZN(new_n79));
  INV_X1    g006(.A(G43gat), .ZN(new_n80));
  INV_X1    g007(.A(G50gat), .ZN(new_n81));
  INV_X1    g008(.A(G57gat), .ZN(new_n82));
  INV_X1    g009(.A(G64gat), .ZN(new_n83));
  INV_X1    g010(.A(G71gat), .ZN(new_n84));
  INV_X1    g011(.A(G78gat), .ZN(new_n85));
  INV_X1    g012(.A(G85gat), .ZN(new_n86));
  INV_X1    g013(.A(G92gat), .ZN(new_n87));
  INV_X1    g014(.A(G99gat), .ZN(new_n88));
  INV_X1    g015(.A(G106gat), .ZN(new_n89));
  INV_X1    g016(.A(G113gat), .ZN(new_n90));
  INV_X1    g017(.A(G120gat), .ZN(new_n91));
  INV_X1    g018(.A(G127gat), .ZN(new_n92));
  INV_X1    g019(.A(G134gat), .ZN(new_n93));
  INV_X1    g020(.A(G141gat), .ZN(new_n94));
  INV_X1    g021(.A(G148gat), .ZN(new_n95));
  INV_X1    g022(.A(G155gat), .ZN(new_n96));
  INV_X1    g023(.A(G162gat), .ZN(new_n97));
  INV_X1    g024(.A(G169gat), .ZN(new_n98));
  INV_X1    g025(.A(G176gat), .ZN(new_n99));
  INV_X1    g026(.A(G183gat), .ZN(new_n100));
  INV_X1    g027(.A(G190gat), .ZN(new_n101));
  INV_X1    g028(.A(G197gat), .ZN(new_n102));
  INV_X1    g029(.A(G204gat), .ZN(new_n103));
  INV_X1    g030(.A(G211gat), .ZN(new_n104));
  INV_X1    g031(.A(G218gat), .ZN(new_n105));
  NAND2_X1  g032(.A1(G225gat), .A2(G233gat), .ZN(new_n106));
  OAI22_X1  g033(.A1(G127gat), .A2(new_n93), .B1(new_n92), .B2(G134gat), .ZN(new_n107));
  OAI22_X1  g034(.A1(new_n90), .A2(new_n91), .B1(G113gat), .B2(G120gat), .ZN(new_n108));
  XNOR2_X1  g035(.A(new_n107), .B(new_n108), .ZN(new_n109));
  XOR2_X1   g036(.A(new_n106), .B(new_n109), .Z(new_n110));
  OAI22_X1  g037(.A1(G155gat), .A2(new_n97), .B1(new_n96), .B2(G162gat), .ZN(new_n111));
  OAI22_X1  g038(.A1(new_n94), .A2(new_n95), .B1(G141gat), .B2(G148gat), .ZN(new_n112));
  XOR2_X1   g039(.A(new_n111), .B(new_n112), .Z(new_n113));
  OAI22_X1  g040(.A1(G57gat), .A2(new_n86), .B1(new_n82), .B2(G85gat), .ZN(new_n114));
  OAI22_X1  g041(.A1(new_n74), .A2(new_n78), .B1(G1gat), .B2(G29gat), .ZN(new_n115));
  XOR2_X1   g042(.A(new_n114), .B(new_n115), .Z(new_n116));
  XOR2_X1   g043(.A(new_n113), .B(new_n116), .Z(new_n117));
  XOR2_X1   g044(.A(new_n110), .B(new_n117), .Z(new_n118));
  NAND2_X1  g045(.A1(G226gat), .A2(G233gat), .ZN(new_n119));
  OAI22_X1  g046(.A1(G211gat), .A2(new_n105), .B1(new_n104), .B2(G218gat), .ZN(new_n120));
  OAI22_X1  g047(.A1(new_n102), .A2(new_n103), .B1(G197gat), .B2(G204gat), .ZN(new_n121));
  XOR2_X1   g048(.A(new_n120), .B(new_n121), .Z(new_n122));
  XOR2_X1   g049(.A(new_n119), .B(new_n122), .Z(new_n123));
  OAI22_X1  g050(.A1(G183gat), .A2(new_n101), .B1(new_n100), .B2(G190gat), .ZN(new_n124));
  OAI22_X1  g051(.A1(new_n98), .A2(new_n99), .B1(G169gat), .B2(G176gat), .ZN(new_n125));
  XOR2_X1   g052(.A(new_n124), .B(new_n125), .Z(new_n126));
  AOI22_X1  g053(.A1(new_n83), .A2(G92gat), .B1(G64gat), .B2(new_n87), .ZN(new_n127));
  OAI22_X1  g054(.A1(new_n75), .A2(new_n79), .B1(G8gat), .B2(G36gat), .ZN(new_n128));
  XNOR2_X1  g055(.A(new_n127), .B(new_n128), .ZN(new_n129));
  XNOR2_X1  g056(.A(new_n126), .B(new_n129), .ZN(new_n130));
  XOR2_X1   g057(.A(new_n123), .B(new_n130), .Z(new_n131));
  INV_X1    g058(.A(new_n131), .ZN(new_n132));
  NAND2_X1  g059(.A1(new_n118), .A2(new_n132), .ZN(new_n133));
  OR2_X1    g060(.A1(new_n118), .A2(new_n132), .ZN(new_n134));
  AOI22_X1  g061(.A1(new_n84), .A2(G99gat), .B1(G71gat), .B2(new_n88), .ZN(new_n135));
  OAI22_X1  g062(.A1(new_n76), .A2(new_n80), .B1(G15gat), .B2(G43gat), .ZN(new_n136));
  XNOR2_X1  g063(.A(new_n135), .B(new_n136), .ZN(new_n137));
  XNOR2_X1  g064(.A(new_n126), .B(new_n137), .ZN(new_n138));
  NAND2_X1  g065(.A1(G227gat), .A2(G233gat), .ZN(new_n139));
  XNOR2_X1  g066(.A(new_n109), .B(new_n139), .ZN(new_n140));
  XOR2_X1   g067(.A(new_n138), .B(new_n140), .Z(new_n141));
  INV_X1    g068(.A(new_n141), .ZN(new_n142));
  AOI22_X1  g069(.A1(new_n85), .A2(G106gat), .B1(G78gat), .B2(new_n89), .ZN(new_n143));
  OAI22_X1  g070(.A1(new_n77), .A2(new_n81), .B1(G22gat), .B2(G50gat), .ZN(new_n144));
  XNOR2_X1  g071(.A(new_n143), .B(new_n144), .ZN(new_n145));
  XNOR2_X1  g072(.A(new_n122), .B(new_n145), .ZN(new_n146));
  NAND2_X1  g073(.A1(G228gat), .A2(G233gat), .ZN(new_n147));
  XOR2_X1   g074(.A(new_n113), .B(new_n147), .Z(new_n148));
  XOR2_X1   g075(.A(new_n146), .B(new_n148), .Z(new_n149));
  INV_X1    g076(.A(new_n149), .ZN(new_n150));
  AOI211_X1 g077(.A(new_n142), .B(new_n150), .C1(new_n133), .C2(new_n134), .ZN(new_n151));
  NOR2_X1   g078(.A1(new_n142), .A2(new_n149), .ZN(new_n152));
  INV_X1    g079(.A(new_n152), .ZN(new_n153));
  NOR2_X1   g080(.A1(new_n141), .A2(new_n150), .ZN(new_n154));
  INV_X1    g081(.A(new_n154), .ZN(new_n155));
  OAI211_X1 g082(.A(new_n118), .B(new_n131), .C1(new_n152), .C2(new_n154), .ZN(new_n156));
  INV_X1    g083(.A(new_n156), .ZN(new_n157));
  NOR2_X1   g084(.A1(new_n151), .A2(new_n157), .ZN(new_n158));
  NAND2_X1  g085(.A1(G229gat), .A2(G233gat), .ZN(new_n159));
  OAI22_X1  g086(.A1(G43gat), .A2(new_n81), .B1(new_n80), .B2(G50gat), .ZN(new_n160));
  OAI22_X1  g087(.A1(new_n78), .A2(new_n79), .B1(G29gat), .B2(G36gat), .ZN(new_n161));
  XNOR2_X1  g088(.A(new_n160), .B(new_n161), .ZN(new_n162));
  XNOR2_X1  g089(.A(new_n159), .B(new_n162), .ZN(new_n163));
  OAI22_X1  g090(.A1(G15gat), .A2(new_n77), .B1(new_n76), .B2(G22gat), .ZN(new_n164));
  OAI22_X1  g091(.A1(new_n74), .A2(new_n75), .B1(G1gat), .B2(G8gat), .ZN(new_n165));
  XOR2_X1   g092(.A(new_n164), .B(new_n165), .Z(new_n166));
  AOI22_X1  g093(.A1(new_n98), .A2(G197gat), .B1(G169gat), .B2(new_n102), .ZN(new_n167));
  OAI22_X1  g094(.A1(new_n90), .A2(new_n94), .B1(G113gat), .B2(G141gat), .ZN(new_n168));
  XNOR2_X1  g095(.A(new_n167), .B(new_n168), .ZN(new_n169));
  XNOR2_X1  g096(.A(new_n166), .B(new_n169), .ZN(new_n170));
  XOR2_X1   g097(.A(new_n163), .B(new_n170), .Z(new_n171));
  INV_X1    g098(.A(new_n171), .ZN(new_n172));
  NAND2_X1  g099(.A1(G230gat), .A2(G233gat), .ZN(new_n173));
  OAI22_X1  g100(.A1(G99gat), .A2(new_n89), .B1(new_n88), .B2(G106gat), .ZN(new_n174));
  OAI22_X1  g101(.A1(new_n86), .A2(new_n87), .B1(G85gat), .B2(G92gat), .ZN(new_n175));
  XOR2_X1   g102(.A(new_n174), .B(new_n175), .Z(new_n176));
  XOR2_X1   g103(.A(new_n173), .B(new_n176), .Z(new_n177));
  OAI22_X1  g104(.A1(G71gat), .A2(new_n85), .B1(new_n84), .B2(G78gat), .ZN(new_n178));
  OAI22_X1  g105(.A1(new_n82), .A2(new_n83), .B1(G57gat), .B2(G64gat), .ZN(new_n179));
  XOR2_X1   g106(.A(new_n178), .B(new_n179), .Z(new_n180));
  AOI22_X1  g107(.A1(new_n99), .A2(G204gat), .B1(G176gat), .B2(new_n103), .ZN(new_n181));
  OAI22_X1  g108(.A1(new_n91), .A2(new_n95), .B1(G120gat), .B2(G148gat), .ZN(new_n182));
  XNOR2_X1  g109(.A(new_n181), .B(new_n182), .ZN(new_n183));
  XNOR2_X1  g110(.A(new_n180), .B(new_n183), .ZN(new_n184));
  XOR2_X1   g111(.A(new_n177), .B(new_n184), .Z(new_n185));
  INV_X1    g112(.A(new_n185), .ZN(new_n186));
  NAND2_X1  g113(.A1(new_n172), .A2(new_n185), .ZN(new_n187));
  AOI22_X1  g114(.A1(new_n101), .A2(G218gat), .B1(G190gat), .B2(new_n105), .ZN(new_n188));
  OAI22_X1  g115(.A1(new_n93), .A2(new_n97), .B1(G134gat), .B2(G162gat), .ZN(new_n189));
  XNOR2_X1  g116(.A(new_n188), .B(new_n189), .ZN(new_n190));
  XNOR2_X1  g117(.A(new_n176), .B(new_n190), .ZN(new_n191));
  NAND2_X1  g118(.A1(G232gat), .A2(G233gat), .ZN(new_n192));
  XNOR2_X1  g119(.A(new_n162), .B(new_n192), .ZN(new_n193));
  XOR2_X1   g120(.A(new_n191), .B(new_n193), .Z(new_n194));
  INV_X1    g121(.A(new_n194), .ZN(new_n195));
  AOI22_X1  g122(.A1(new_n100), .A2(G211gat), .B1(G183gat), .B2(new_n104), .ZN(new_n196));
  OAI22_X1  g123(.A1(new_n92), .A2(new_n96), .B1(G127gat), .B2(G155gat), .ZN(new_n197));
  XNOR2_X1  g124(.A(new_n196), .B(new_n197), .ZN(new_n198));
  XNOR2_X1  g125(.A(new_n180), .B(new_n198), .ZN(new_n199));
  NAND2_X1  g126(.A1(G231gat), .A2(G233gat), .ZN(new_n200));
  XOR2_X1   g127(.A(new_n166), .B(new_n200), .Z(new_n201));
  XOR2_X1   g128(.A(new_n199), .B(new_n201), .Z(new_n202));
  INV_X1    g129(.A(new_n202), .ZN(new_n203));
  NAND2_X1  g130(.A1(new_n194), .A2(new_n203), .ZN(new_n204));
  OR3_X1    g131(.A1(new_n187), .A2(new_n204), .A3(new_n158), .ZN(new_n205));
  NOR2_X1   g132(.A1(new_n118), .A2(new_n205), .ZN(new_n206));
  XNOR2_X1  g133(.A(new_n74), .B(new_n206), .ZN(G1324gat));
  NOR2_X1   g134(.A1(new_n131), .A2(new_n205), .ZN(new_n208));
  XNOR2_X1  g135(.A(new_n75), .B(new_n208), .ZN(G1325gat));
  NOR2_X1   g136(.A1(new_n141), .A2(new_n205), .ZN(new_n210));
  XNOR2_X1  g137(.A(new_n76), .B(new_n210), .ZN(G1326gat));
  NOR2_X1   g138(.A1(new_n149), .A2(new_n205), .ZN(new_n212));
  XNOR2_X1  g139(.A(new_n77), .B(new_n212), .ZN(G1327gat));
  NAND2_X1  g140(.A1(new_n195), .A2(new_n202), .ZN(new_n214));
  OR3_X1    g141(.A1(new_n187), .A2(new_n214), .A3(new_n158), .ZN(new_n215));
  NOR2_X1   g142(.A1(new_n118), .A2(new_n215), .ZN(new_n216));
  XNOR2_X1  g143(.A(new_n78), .B(new_n216), .ZN(G1328gat));
  NOR2_X1   g144(.A1(new_n131), .A2(new_n215), .ZN(new_n218));
  XNOR2_X1  g145(.A(new_n79), .B(new_n218), .ZN(G1329gat));
  NOR2_X1   g146(.A1(new_n141), .A2(new_n215), .ZN(new_n220));
  XOR2_X1   g147(.A(G43gat), .B(new_n220), .Z(G1330gat));
  NOR2_X1   g148(.A1(new_n149), .A2(new_n215), .ZN(new_n222));
  XNOR2_X1  g149(.A(new_n81), .B(new_n222), .ZN(G1331gat));
  NAND2_X1  g150(.A1(new_n171), .A2(new_n186), .ZN(new_n224));
  OR3_X1    g151(.A1(new_n204), .A2(new_n224), .A3(new_n158), .ZN(new_n225));
  NOR2_X1   g152(.A1(new_n118), .A2(new_n225), .ZN(new_n226));
  XNOR2_X1  g153(.A(new_n82), .B(new_n226), .ZN(G1332gat));
  NOR2_X1   g154(.A1(new_n131), .A2(new_n225), .ZN(new_n228));
  XOR2_X1   g155(.A(G64gat), .B(new_n228), .Z(G1333gat));
  NOR2_X1   g156(.A1(new_n141), .A2(new_n225), .ZN(new_n230));
  XNOR2_X1  g157(.A(new_n84), .B(new_n230), .ZN(G1334gat));
  NOR2_X1   g158(.A1(new_n149), .A2(new_n225), .ZN(new_n232));
  XNOR2_X1  g159(.A(new_n85), .B(new_n232), .ZN(G1335gat));
  OR3_X1    g160(.A1(new_n214), .A2(new_n224), .A3(new_n158), .ZN(new_n234));
  NOR2_X1   g161(.A1(new_n118), .A2(new_n234), .ZN(new_n235));
  XNOR2_X1  g162(.A(new_n86), .B(new_n235), .ZN(G1336gat));
  NOR2_X1   g163(.A1(new_n131), .A2(new_n234), .ZN(new_n237));
  XNOR2_X1  g164(.A(new_n87), .B(new_n237), .ZN(G1337gat));
  NOR2_X1   g165(.A1(new_n141), .A2(new_n234), .ZN(new_n239));
  XNOR2_X1  g166(.A(new_n88), .B(new_n239), .ZN(G1338gat));
  NOR2_X1   g167(.A1(new_n149), .A2(new_n234), .ZN(new_n241));
  XNOR2_X1  g168(.A(new_n89), .B(new_n241), .ZN(G1339gat));
  AOI211_X1 g169(.A(new_n195), .B(new_n203), .C1(new_n187), .C2(new_n224), .ZN(new_n243));
  AOI211_X1 g170(.A(new_n172), .B(new_n186), .C1(new_n204), .C2(new_n214), .ZN(new_n244));
  NOR2_X1   g171(.A1(new_n243), .A2(new_n244), .ZN(new_n245));
  OR3_X1    g172(.A1(new_n134), .A2(new_n155), .A3(new_n245), .ZN(new_n246));
  NOR2_X1   g173(.A1(new_n171), .A2(new_n246), .ZN(new_n247));
  XNOR2_X1  g174(.A(new_n90), .B(new_n247), .ZN(G1340gat));
  NOR2_X1   g175(.A1(new_n185), .A2(new_n246), .ZN(new_n249));
  XNOR2_X1  g176(.A(new_n91), .B(new_n249), .ZN(G1341gat));
  NOR2_X1   g177(.A1(new_n202), .A2(new_n246), .ZN(new_n251));
  XOR2_X1   g178(.A(G127gat), .B(new_n251), .Z(G1342gat));
  NOR2_X1   g179(.A1(new_n194), .A2(new_n246), .ZN(new_n253));
  XNOR2_X1  g180(.A(new_n93), .B(new_n253), .ZN(G1343gat));
  OR3_X1    g181(.A1(new_n134), .A2(new_n153), .A3(new_n245), .ZN(new_n255));
  NOR2_X1   g182(.A1(new_n171), .A2(new_n255), .ZN(new_n256));
  XNOR2_X1  g183(.A(new_n94), .B(new_n256), .ZN(G1344gat));
  NOR2_X1   g184(.A1(new_n185), .A2(new_n255), .ZN(new_n258));
  XNOR2_X1  g185(.A(new_n95), .B(new_n258), .ZN(G1345gat));
  NOR2_X1   g186(.A1(new_n202), .A2(new_n255), .ZN(new_n260));
  XOR2_X1   g187(.A(G155gat), .B(new_n260), .Z(G1346gat));
  NOR2_X1   g188(.A1(new_n194), .A2(new_n255), .ZN(new_n262));
  XNOR2_X1  g189(.A(new_n97), .B(new_n262), .ZN(G1347gat));
  OR3_X1    g190(.A1(new_n133), .A2(new_n155), .A3(new_n245), .ZN(new_n264));
  NOR2_X1   g191(.A1(new_n171), .A2(new_n264), .ZN(new_n265));
  XOR2_X1   g192(.A(G169gat), .B(new_n265), .Z(G1348gat));
  NOR2_X1   g193(.A1(new_n185), .A2(new_n264), .ZN(new_n267));
  XNOR2_X1  g194(.A(new_n99), .B(new_n267), .ZN(G1349gat));
  NOR2_X1   g195(.A1(new_n202), .A2(new_n264), .ZN(new_n269));
  XOR2_X1   g196(.A(G183gat), .B(new_n269), .Z(G1350gat));
  NOR2_X1   g197(.A1(new_n194), .A2(new_n264), .ZN(new_n271));
  XNOR2_X1  g198(.A(new_n101), .B(new_n271), .ZN(G1351gat));
  OR3_X1    g199(.A1(new_n133), .A2(new_n153), .A3(new_n245), .ZN(new_n273));
  NOR2_X1   g200(.A1(new_n171), .A2(new_n273), .ZN(new_n274));
  XNOR2_X1  g201(.A(new_n102), .B(new_n274), .ZN(G1352gat));
  NOR2_X1   g202(.A1(new_n185), .A2(new_n273), .ZN(new_n276));
  XNOR2_X1  g203(.A(new_n103), .B(new_n276), .ZN(G1353gat));
  NOR2_X1   g204(.A1(new_n202), .A2(new_n273), .ZN(new_n278));
  XOR2_X1   g205(.A(G211gat), .B(new_n278), .Z(G1354gat));
  NOR2_X1   g206(.A1(new_n194), .A2(new_n273), .ZN(new_n280));
  XNOR2_X1  g207(.A(new_n105), .B(new_n280), .ZN(G1355gat));
endmodule


