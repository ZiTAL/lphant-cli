using System;
using System.Collections;
using System.IO;
using System.Text;
using System.Xml;
using eLePhant.Types;

namespace eLePhant.eDonkey;

internal class CFriendsList
{
	public ArrayList List;

	private string _xmlRootNode;

	private string _version;

	private string _currentversion;

	private string _configDirectory;

	private string _fileName;

	public CFriendsList()
	{
		_xmlRootNode = "lphantFriendsList";
		_version = "0.2";
		_configDirectory = CKernel.DllDirectory;
		_fileName = "friends.xml";
		List = new ArrayList();
		Load();
	}

	private int m_FindFriend(uint ID, byte[] ClientHash, ushort Port)
	{
		if (ClientHash != null)
		{
			for (int i = 0; i != List.Count; i++)
			{
				SFriend sFriend = (SFriend)List[i];
				byte[] Hash = sFriend.UserHash;
				if (Hash != null && CKernel.SameHash(ref ClientHash, ref Hash))
				{
					return i;
				}
			}
		}
		for (int j = 0; j != List.Count; j++)
		{
			SFriend sFriend = (SFriend)List[j];
			if (sFriend.ID == ID)
			{
				sFriend = (SFriend)List[j];
				if (sFriend.Port == Port)
				{
					return j;
				}
			}
		}
		return -1;
	}

	public void ChangeFriendSlotAssigned(uint ID, byte[] ClientHash, ushort Port, bool assigned)
	{
		int num = m_FindFriend(ID, ClientHash, Port);
		if (num >= 0)
		{
			SFriend sFriend = (SFriend)List[num];
			sFriend.FriendSlot = assigned;
			CClient client = CKernel.ClientsList.GetClient(sFriend.ID, sFriend.Port, sFriend.ServerIP, sFriend.UserHash);
			List[num] = sFriend;
			if (client != null)
			{
				Constants.FriendLevel friendStatus = ((!assigned) ? Constants.FriendLevel.Friend : Constants.FriendLevel.FriendSlot);
				client.FriendStatus = friendStatus;
			}
			Save();
		}
	}

	public void Add(uint ID, ushort Port, uint ServerIP, byte[] ClientHash, ushort ServerPort, string OurName, string Name, string Software, uint Version)
	{
		int num = m_FindFriend(ID, ClientHash, Port);
		if (num >= 0)
		{
			SFriend sFriend = (SFriend)List[num];
			if (OurName != "")
			{
				sFriend.OurName = OurName;
			}
			sFriend.Name = Name;
			sFriend.ID = ID;
			sFriend.Port = Port;
			if (ServerIP != 0)
			{
				sFriend.ServerIP = ServerIP;
			}
			if (ServerPort != 0)
			{
				sFriend.ServerPort = ServerPort;
			}
			sFriend.LastOnline = DateTime.Now;
			if (Software != null)
			{
				sFriend.Software = Software;
			}
			if (Version != 0)
			{
				sFriend.Version = Version;
			}
			if (ClientHash != null)
			{
				sFriend.UserHash = ClientHash;
			}
			List[num] = sFriend;
		}
		else
		{
			SFriend sFriend2 = default(SFriend);
			sFriend2.OurName = OurName;
			sFriend2.Name = Name;
			sFriend2.UserHash = ClientHash;
			sFriend2.ID = ID;
			sFriend2.Port = Port;
			sFriend2.ServerPort = ServerPort;
			sFriend2.ServerIP = ServerIP;
			sFriend2.LastOnline = DateTime.Now;
			sFriend2.Software = Software;
			sFriend2.Version = Version;
			sFriend2.FriendSlot = false;
			List.Add(sFriend2);
			Constants.FriendLevel friendLevel = Constants.FriendLevel.Friend;
			CKernel.ClientsList.AddClient(sFriend2.ID, sFriend2.Port, 0u, sFriend2.UserHash, sFriend2.Port, null, friendLevel);
		}
		Save();
	}

	public void Delete(byte[] ClientHash, uint ID, ushort Port)
	{
		int num = m_FindFriend(ID, ClientHash, Port);
		if (num >= 0)
		{
			CClient client = CKernel.ClientsList.GetClient(ID, Port, 0u, ClientHash);
			if (client != null)
			{
				client.FriendStatus = Constants.FriendLevel.NoFriend;
			}
			List.RemoveAt(num);
			Save();
		}
	}

	public bool Save()
	{
		//IL_0008: Unknown result type (might be due to invalid IL or missing references)
		//IL_000e: Expected O, but got Unknown
		lock (this)
		{
			try
			{
				XmlDocument val = new XmlDocument();
				val.LoadXml("<?xml version=\"1.0\"?>\n<" + _xmlRootNode + " version = \"" + _version + "\" />");
				((XmlNode)val.DocumentElement).AppendChild((XmlNode)(object)ToXmlElement(val));
				val.Save(Path.Combine(_configDirectory, _fileName));
			}
			catch
			{
				return false;
			}
			return true;
		}
	}

	public bool Load()
	{
		//IL_0000: Unknown result type (might be due to invalid IL or missing references)
		//IL_0006: Expected O, but got Unknown
		try
		{
			XmlDocument val = new XmlDocument();
			val.Load(Path.Combine(_configDirectory, _fileName));
			_currentversion = ((XmlNode)((XmlNode)val.DocumentElement).Attributes["version"]).InnerText;
			return SetValueFromXmlElement(((XmlNode)val.DocumentElement)["Friends"]);
		}
		catch (FileNotFoundException)
		{
			return false;
		}
		catch (Exception ex2)
		{
			Console.WriteLine("Exception while load FriendsList from stream :\n" + ex2.Message);
			return false;
		}
	}

	private bool SetValueFromXmlElement(XmlElement element)
	{
		//IL_001b: Unknown result type (might be due to invalid IL or missing references)
		//IL_0021: Expected O, but got Unknown
		try
		{
			XmlNodeList childNodes = ((XmlNode)element).ChildNodes;
			foreach (XmlElement item in childNodes)
			{
				XmlElement val = item;
				if (!(((XmlNode)val).Name == "Friend"))
				{
					continue;
				}
				SFriend sFriend = default(SFriend);
				sFriend.FriendSlot = false;
				if (((XmlNode)((XmlNode)val).Attributes["UserHash"]).InnerText != "")
				{
					byte[] userHash = null;
					switch (_currentversion)
					{
					case "0.1":
						userHash = new byte[((XmlNode)((XmlNode)val).Attributes["UserHash"]).InnerText.Length];
						userHash = Encoding.Default.GetBytes(((XmlNode)((XmlNode)val).Attributes["UserHash"]).InnerText);
						break;
					case "0.2":
						userHash = Convert.FromBase64String(((XmlNode)((XmlNode)val).Attributes["UserHash"]).InnerText);
						break;
					}
					sFriend.UserHash = userHash;
				}
				else
				{
					sFriend.UserHash = null;
				}
				sFriend.ID = uint.Parse(((XmlNode)((XmlNode)val).Attributes["ID"]).InnerText);
				sFriend.OurName = ((XmlNode)((XmlNode)val).Attributes["OurName"]).InnerText;
				sFriend.Name = ((XmlNode)((XmlNode)val).Attributes["Name"]).InnerText;
				sFriend.Port = ushort.Parse(((XmlNode)((XmlNode)val).Attributes["Port"]).InnerText);
				sFriend.Software = ((XmlNode)((XmlNode)val).Attributes["Software"]).InnerText;
				sFriend.Version = uint.Parse(((XmlNode)((XmlNode)val).Attributes["Version"]).InnerText);
				ref DateTime lastOnline = ref sFriend.LastOnline;
				lastOnline = new DateTime(long.Parse(((XmlNode)((XmlNode)val).Attributes["LastOnline"]).InnerText));
				if (((XmlNode)val).Attributes["FriendSlot"] != null)
				{
					sFriend.FriendSlot = bool.Parse(((XmlNode)((XmlNode)val).Attributes["FriendSlot"]).InnerText);
				}
				List.Add(sFriend);
				Constants.FriendLevel friendLevel = ((!sFriend.FriendSlot) ? Constants.FriendLevel.Friend : Constants.FriendLevel.FriendSlot);
				CKernel.ClientsList.AddClient(sFriend.ID, sFriend.Port, 0u, sFriend.UserHash, sFriend.Port, null, friendLevel);
			}
		}
		catch
		{
			CLog.Log(Constants.Log.Info, "Error loading friends list");
			return false;
		}
		return true;
	}

	private XmlElement ToXmlElement(XmlDocument doc)
	{
		XmlElement val = doc.CreateElement("Friends");
		for (int i = 0; i < List.Count; i++)
		{
			SFriend sFriend = (SFriend)List[i];
			XmlElement val2 = doc.CreateElement("Friend");
			XmlAttribute val3 = doc.CreateAttribute("UserHash");
			if (sFriend.UserHash != null)
			{
				switch (_version)
				{
				case "0.1":
					((XmlNode)val3).InnerText = Encoding.Default.GetString(sFriend.UserHash);
					break;
				case "0.2":
					((XmlNode)val3).InnerText = Convert.ToBase64String(sFriend.UserHash);
					break;
				}
			}
			else
			{
				((XmlNode)val3).InnerText = "";
			}
			((XmlNode)val2).Attributes.Append(val3);
			val3 = doc.CreateAttribute("ID");
			((XmlNode)val3).InnerText = sFriend.ID.ToString();
			((XmlNode)val2).Attributes.Append(val3);
			val3 = doc.CreateAttribute("OurName");
			((XmlNode)val3).InnerText = sFriend.OurName;
			((XmlNode)val2).Attributes.Append(val3);
			val3 = doc.CreateAttribute("Name");
			((XmlNode)val3).InnerText = sFriend.Name;
			((XmlNode)val2).Attributes.Append(val3);
			val3 = doc.CreateAttribute("Port");
			((XmlNode)val3).InnerText = sFriend.Port.ToString();
			((XmlNode)val2).Attributes.Append(val3);
			val3 = doc.CreateAttribute("Software");
			((XmlNode)val3).InnerText = sFriend.Software;
			((XmlNode)val2).Attributes.Append(val3);
			val3 = doc.CreateAttribute("Version");
			((XmlNode)val3).InnerText = sFriend.Version.ToString();
			((XmlNode)val2).Attributes.Append(val3);
			val3 = doc.CreateAttribute("LastOnline");
			((XmlNode)val3).InnerText = sFriend.LastOnline.Ticks.ToString();
			((XmlNode)val2).Attributes.Append(val3);
			val3 = doc.CreateAttribute("FriendSlot");
			((XmlNode)val3).InnerText = sFriend.FriendSlot.ToString();
			((XmlNode)val2).Attributes.Append(val3);
			((XmlNode)val).AppendChild((XmlNode)(object)val2);
		}
		return val;
	}
}
